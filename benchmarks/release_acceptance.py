"""Exercise the release CLI and independent recovery on disposable Windows fixtures."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import struct
import subprocess
import tempfile
import time

def main():
    parser=argparse.ArgumentParser()
    parser.add_argument("--bin",type=Path,required=True)
    parser.add_argument("--scratch",type=Path,required=True)
    parser.add_argument("--jxl-tools",type=Path)
    parser.add_argument("--flac-tools",type=Path)
    parser.add_argument("--clamav",action="store_true",help="Require installed ClamAV and its local signatures")
    parser.add_argument("--evidence",type=Path)
    args=parser.parse_args()
    binary=args.bin.resolve()/"omnipack.exe"
    restore=binary.with_name("omnirestore.exe")
    def call(*argv,ok=True):
        result=subprocess.run([binary,"--quiet",*map(str,argv)],capture_output=True,encoding="utf-8")
        if ok and result.returncode:raise RuntimeError(result.stderr)
        if not ok:assert result.returncode!=0;return result.stderr
        return json.loads(result.stdout),result.stderr
    evidence={}
    with tempfile.TemporaryDirectory(prefix="omnipack-acceptance-",dir=args.scratch.resolve()) as scratch:
        root=Path(scratch);out=root/"output";out.mkdir()
        if args.clamav:
            diag,_=call("clam-diagnostics")
            assert diag["available"], "ClamAV is missing from its supported installation path"
            assert diag["exit_code"]==0 and "/" in diag["version_and_signatures"], "No ClamAV signature info"
            folder=root/"benign";folder.mkdir()
            (folder/"sample.txt").write_text("Ordinary storage fixture",encoding="ascii")
            scan,_=call("security-scan","clamav",folder)
            assert scan["exit_code"]==0 and scan["summary"]["files"]==1 and scan["summary"]["findings"]==0, scan["status"]
            evidence["clamav"]={"version":diag["version_and_signatures"],"benign_exit_code":scan["exit_code"],"files":scan["summary"]["files"],"signatures":scan["summary"]["signatures"]}
            if diag.get("managed"):
                # A local hash for our own ordinary text. Never add it to the installed databases.
                engine=Path(os.environ["LOCALAPPDATA"])/"OmniPack"/"ClamAV-1.5.5"/"clamscan.exe"
                sample=folder/"sample.txt"
                plain=sample.read_bytes()
                test_db=root/"fixture.hsb"
                test_db.write_text(f"{hashlib.sha256(plain).hexdigest()}:{len(plain)}:OmniPack.Benign.QA\n",encoding="ascii")
                result=subprocess.run([engine,"--database="+str(test_db),sample],capture_output=True)
                assert result.returncode==1 and b"OmniPack.Benign.QA" in result.stdout
                assert sample.read_bytes()==plain
                evidence["clamav"]["isolated_benign_match_code"]=result.returncode
        for mode in ["quick","full"]:
            refusal=call("defender-scan",mode,ok=False)
            assert "remediation" in refusal.lower()
        evidence["defender_system_consent"]="Quick and full both stopped without acknowledgement"
        trials=[]
        for name,sizes,profile in [("tiny",[4096,6912],"maximum"),("mixed",[65536,300000,1200000],"balanced"),("longer",[4<<20,5<<20,7<<20],"quiet")]:
            scope=root/name;scope.mkdir()
            for i,size in enumerate(sizes):
                pattern=(f"Sensor fixture {i}, interval {i*7+3}\n"*4).encode()
                (scope/f"sample-{i}.csv").write_bytes((pattern*((size//len(pattern))+1))[:size])
            plan,err=call("plan",scope)
            dest=root/(name+"-plan.json");dest.write_text(json.dumps(plan),encoding="utf-8")
            digest=re.search(r"Approval fingerprint: ([a-f0-9]{64})",err)[1]
            start=time.perf_counter()
            result,_=call("apply",dest,out,"--root",scope,"--approve",digest,"--profile",profile)
            wall=time.perf_counter()-start
            assert result["verified"]==len(sizes) and result["failed"]==0 and result["actual_reclaimed_bytes"]==0
            limits=result["worker_limits"]
            assert limits["windows_job_verified"] and limits["processes"]==1
            memory,rate,cpu={"quiet":(384<<20,8<<20,3500),"balanced":(768<<20,64<<20,7500),"maximum":(None,None,None)}[profile]
            assert (limits["process_commit_bytes"],limits["transfer_bytes_per_second"],limits["cpu_rate_per_10000"])==(memory,rate,cpu)
            if rate:
                assert result["engine_seconds"]>=4*sum(sizes)/rate
            trials.append(dict(limits=limits,name=name,profile=profile,bytes=sum(sizes),files=len(sizes),sample_s=plan["estimated_seconds"],estimate_s=result["estimated_with_profile_seconds"],engine_s=result["engine_seconds"],process_wall_s=wall,wall_estimate_s=result["estimated_process_wall_seconds"],error_s=wall-result["estimated_process_wall_seconds"],worker_cpu_s=result["worker_cpu_seconds"],process_io_bytes=result["process_io_bytes"],end_private_bytes=result["process_private_bytes"]))
            if name=="tiny":
                old=list(Path(result["directory"]).glob("*.omni"))
                resumed,_=call("apply",dest,out,"--resume","--root",scope,"--approve",digest)
                assert resumed["reused"]==len(sizes) and old==list(Path(result["directory"]).glob("*.omni"))
                first=old[0];data=bytearray(first.read_bytes());data[-1]^=3;first.write_bytes(data)
                call("apply",dest,out,"--resume","--root",scope,"--approve",digest,ok=False)
                assert first.read_bytes()==data
        evidence["batch_timing"]=trials
        tensors=root/"weights.safetensors";weights=struct.pack("<4f",1.5,-2,0,4)
        head=json.dumps({"values":{"dtype":"F32","shape":[4],"data_offsets":[0,16]},"__metadata__":{"source":"disposable"}}).encode()
        head+=b" "*(-len(head)%8);tensors.write_bytes(struct.pack("<Q",len(head))+head+weights)
        gguf=root/"weights.gguf"
        prefix=b"GGUF"+struct.pack("<IQQ",3,1,0)+struct.pack("<Q",6)+b"values"+struct.pack("<IQIQ",1,4,0,0)
        gguf.write_bytes(prefix+b"\0"*(-len(prefix)%32)+weights)
        for file in [tensors,gguf]:
            model,_=call("inspect-model",file);assert model["tensor_bytes"]==16 and model["tensors"]==1
            archive=out/(file.name+".omni");recovered=out/file.name
            call("compress",file,archive,"--codec","weights")
            subprocess.run([restore,archive,recovered],check=True,stdout=subprocess.DEVNULL)
            assert recovered.read_bytes()==file.read_bytes() and struct.unpack("<4f",recovered.read_bytes()[-16:])==(1.5,-2,0,4)
            file.write_bytes(file.read_bytes()[:-1]);call("inspect-model",file,ok=False)
            call("compress",file,out/(file.name+"-bad.omni"),"--codec","weights",ok=False)
        # A tensor spanning full and partial transform blocks, checked outside the decoder.
        size=32771
        big=root/"large.safetensors"
        header=json.dumps({"values":{"dtype":"F32","shape":[size],"data_offsets":[0,size*4]}},separators=(",",":")).encode()
        header+=b" "*(-len(header)%8)
        body=b"".join(struct.pack("<f",i/32) for i in range(size))
        big.write_bytes(struct.pack("<Q",len(header))+header+body)
        output=out/"matrix.omni"; recovered=out/"matrix.safetensors"
        proof,_=call("compress",big,output,"--codec","weights")
        subprocess.run([restore,output,recovered],check=True,stdout=subprocess.DEVNULL)
        assert recovered.read_bytes()==big.read_bytes() and proof["archive_bytes"]<big.stat().st_size
        assert struct.unpack("<f",recovered.read_bytes()[-4:])[0]==(size-1)/32
        evidence["weights"]={"source":big.stat().st_size,"archive":output.stat().st_size,"elements":size}
        evidence["models"]="Two valid headers, two truncations, two byte-identical weight codec recoveries"
        source=root/"read-mostly.txt";source.write_bytes(b"Ordinary read-mostly fixture, safe and reversible.\n"*40000)
        wof=out/"compressed.txt";v,_=call("wof-copy",source,wof)
        assert wof.read_bytes()==source.read_bytes() and 0<v["allocated_after"]<v["allocated_before"] and v["actual_reclaimed_bytes"]==0
        evidence["wof"]={k:v[k] for k in ("allocated_before","allocated_after","logical_bytes","actual_reclaimed_bytes")}
        if args.jxl_tools:
            from PIL import Image
            pic=root/"photo.jpg";im=Image.new("RGB",(640,480),(117,60,42));exif=Image.Exif();exif[270]="OmniPack disposable metadata";im.save(pic,quality=94,exif=exif)
            candidate=out/"photo.jxl";v,_=call("exact-jpeg",pic,candidate,"--tools",args.jxl_tools.resolve())
            restored=out/"photo-restored.jpg"
            subprocess.run([args.jxl_tools.resolve()/"djxl.exe",candidate,restored],check=True,capture_output=True)
            assert restored.read_bytes()==pic.read_bytes()
            with Image.open(restored) as read:assert read.getexif()[270]==exif[270]
            evidence["exact_jpeg"]={k:v[k] for k in ("original_bytes","packed_bytes","sha256")}
        if args.flac_tools:
            import wave
            pcm=struct.pack("<512h",*range(-256,256))*80
            recording=root/"sample.wav";encoded=out/"recording.flac"
            with wave.open(str(recording),"wb") as wav:
                wav.setparams((1,2,44100,0,"NONE","not compressed"))
                wav.writeframes(pcm)
            v,_=call("exact-flac",recording,encoded,"--tools",args.flac_tools.resolve())
            decoded=subprocess.check_output(["ffmpeg","-v","error","-i",encoded,"-f","s16le","-"])
            assert decoded==pcm and hashlib.sha256(recording.read_bytes()).hexdigest()==v["sha256"]
            evidence["flac"]={k:v[k] for k in ("original_bytes","packed_bytes","sha256")}
        tele,_=call("telemetry")
        evidence["telemetry"]={k:tele[k] for k in ("cpu_percent","disk_read_bytes_per_second","disk_write_bytes_per_second")}
        assert 0<=tele["cpu_percent"]<=100 and tele["sample"]["available_memory_bytes"]>0
        txt="preserve this temporary file\n"*5000
        tmp=root/"old-review.tmp";tmp.write_text(txt);old=time.time()-35*86400;os.utime(tmp,(old,old))
        review,_=call("cleanup",tmp);backup=out/"recovery.omni"
        call("cleanup",tmp,"--approve","invalid","--backup",backup,ok=False)
        assert tmp.exists() and not backup.exists()
        v,_=call("cleanup",tmp,"--approve",review["fingerprint"],"--backup",backup)
        assert not tmp.exists() and v["actual_reclaimed_bytes"]==0
        recovered=out/"restored.tmp";subprocess.run([restore,backup,recovered],check=True,stdout=subprocess.DEVNULL);assert recovered.read_text()==txt
        # Restore only this test item by its generated folder and filename, with the Windows Shell.
        ps="$sh=New-Object -ComObject Shell.Application; $bin=$sh.NameSpace(10); $match=@($bin.Items()|Where-Object {$_.ExtendedProperty('System.Recycle.DeletedFrom') -eq $env:OMNIPACK_FIXTURE_DIR -and $_.ExtendedProperty('System.FileName') -eq 'old-review.tmp'}); if($match.Count -ne 1){throw 'Fixture recycle entry unavailable'}; $match[0].InvokeVerb('undelete')"
        subprocess.run(["powershell.exe","-NoProfile","-NonInteractive","-Command",ps],check=True,env={**os.environ,"OMNIPACK_FIXTURE_DIR":str(root)})
        for _ in range(100):
            if tmp.exists():break
            time.sleep(.1)
        assert tmp.read_text()==txt
        evidence["cleanup"]="Recycled one stale file, verified archive recovery, restored the same Recycle Bin entry"
    report=json.dumps(evidence,indent=2)
    if args.evidence:args.evidence.write_text(report+"\n",encoding="utf-8")
    print(report)
if __name__=="__main__":main()
