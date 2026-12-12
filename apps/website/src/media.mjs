import { optimizePng } from './png.mjs'
import { withOutput } from './disk.mjs'

export function mediaKind(name) {
  const ext = name.split('.').pop().toLowerCase()
  return ['jpg','jpeg'].includes(ext) ? 'jpeg' : ['mp4','mov','webm','png'].includes(ext) ? ext : null
}

async function photo(file) {
  const header = new Uint8Array(await file.slice(0,3).arrayBuffer())
  if (header[0] !== 255 || header[1] !== 216 || header[2] !== 255) throw Error('The selected file does not contain JPEG data.')
  if (typeof OffscreenCanvas === 'undefined' || typeof createImageBitmap !== 'function') throw Error('This browser cannot encode a JPEG locally.')
  const bitmap = await createImageBitmap(file)
  const { width, height } = bitmap
  let encoded
  try {
    const canvas = new OffscreenCanvas(width,height)
    const ctx = canvas.getContext('2d', {alpha:false})
    if (!ctx) throw Error('The device could not allocate the image canvas.')
    ctx.drawImage(bitmap,0,0)
    encoded = await canvas.convertToBlob({type:'image/jpeg', quality:0.82})
  } finally { bitmap.close() }
  if (encoded.type !== 'image/jpeg') throw Error('JPEG encoding is unavailable on this device.')
  const check = await createImageBitmap(encoded)
  try {
    if (check.width !== width || check.height !== height) throw Error('JPEG dimensions changed during encoding.')
  } finally { check.close() }
  return encoded
}

async function video(file, kind, directory, progress) {
  if (typeof VideoEncoder === 'undefined' || typeof VideoDecoder === 'undefined') throw Error('Video encoding is unavailable in this browser. Choose exact archive or try another device.')
  const { Input, Output, MP4, QTFF, WEBM, BlobSource, Conversion, StreamTarget, AppendOnlyStreamTarget, Mp4OutputFormat, MovOutputFormat, WebMOutputFormat, VideoSampleSink } = await import('mediabunny')
  const formats = {mp4:MP4, mov:QTFF, webm:WEBM}
  const allowed = formats[kind]
  const open = blob => new Input({formats:[allowed],source:new BlobSource(blob)})
  const input = open(file)
  try {
    if (await input.getFormat() !== allowed) throw Error('The video container differs from its filename.')
    const tracks = await input.getVideoTracks()
    if (tracks.length !== 1) throw Error('Choose a video with one picture track, or use exact archive to preserve every track.')
    const duration = await input.computeDuration()
    if (!(duration > 0 && Number.isFinite(duration))) throw Error('Cannot determine the video duration.')
    const bitrate = Math.max(48000, Math.min(20000000, Math.round(file.size * 8 / duration * 0.55)))
    async function encode(target) {
      const format = kind === 'mp4' ? new Mp4OutputFormat({fastStart:'fragmented'})
        : kind === 'mov' ? new MovOutputFormat({fastStart:'fragmented'}) : new WebMOutputFormat({appendOnly:!directory})
      const conversion = await Conversion.init({input, output:new Output({format,target}), tracks:'all',
        video:{forceTranscode:true, bitrate, codec:kind === 'webm' ? 'vp9' : 'avc'}, showWarnings:false})
      if (!conversion.isValid || conversion.discardedTracks.length) throw Error('This device cannot encode the requested video and retain its recognized tracks. Choose exact archive to keep the file intact.')
      conversion.onProgress = fraction => progress({phase:'Encoding video', done:Math.round(fraction*file.size)})
      await conversion.execute()
    }
    let outputFile
    if (directory) {
      outputFile = await withOutput(directory, 'media', write => encode(new StreamTarget(new WritableStream({
        write(chunk) { write(chunk.data, chunk.position) }
      }), {chunked:true, chunkSize:1024*1024})))
    } else {
      const pipe = new TransformStream()
      const collected = new Response(pipe.readable).blob()
      // Both branches consume the same stream. Observe a reader failure even
      // when conversion rejects first, then let the worker release its storage.
      collected.catch(()=>{})
      await encode(new AppendOnlyStreamTarget(pipe.writable))
      outputFile = await collected
    }
    const check = open(outputFile)
    try {
      const [outputTrack] = await check.getVideoTracks()
      if (!outputTrack || (await check.getAudioTracks()).length !== (await input.getAudioTracks()).length ||
          (await check.getTracks()).length !== (await input.getTracks()).length ||
          await outputTrack.getDisplayWidth() !== await tracks[0].getDisplayWidth() ||
          await outputTrack.getDisplayHeight() !== await tracks[0].getDisplayHeight() ||
          Math.abs(await check.computeDuration()-duration) > Math.max(0.1, Math.min(1,duration*0.001))) {
        throw Error('The encoded video failed its track, dimension or duration check.')
      }
      const start = await check.getFirstTimestamp([outputTrack])
      const sample = await new VideoSampleSink(outputTrack).getSample(start + 0.001)
      if (!sample) throw Error('The encoded video failed its first-frame playback check.')
      sample.close()
    } finally { check.dispose() }
    return outputFile
  } finally { input.dispose() }
}

export async function mediaCopy(file, directory, progress) {
  const started = performance.now()
  const kind = mediaKind(file.name)
  if (!kind) throw Error('Same-format encoding supports JPEG, MP4, MOV and WebM. Choose exact archive for other files.')
  const candidate = kind === 'png' ? await optimizePng(file) : kind === 'jpeg' ? await photo(file) : await video(file, kind, directory, progress)
  const keptOriginal = candidate.size >= file.size
  return { packed:keptOriginal ? file : candidate, keptOriginal, totalMs:performance.now()-started }
}

export async function inspectMedia(file){
  const {Input,BlobSource,MP4,QTFF,WEBM,MATROSKA,WAVE,FLAC,MP3,ADTS}=await import('mediabunny')
  const input=new Input({formats:[MP4,QTFF,WEBM,MATROSKA,WAVE,FLAC,MP3,ADTS],source:new BlobSource(file)})
  try{
    const format=(await input.getFormat()).name
    const tracks=await input.getTracks()
    if(tracks.length>128)throw Error('Track count exceeds the inspection budget.')
    return {format,tracks:await Promise.all(tracks.map(async t=>{
      const codec=await t.getCodec()||'unknown codec'
      if(t.isAudioTrack())return 'Audio · '+codec+' · '+await t.getNumberOfChannels()+' channels · '+await t.getSampleRate()+' Hz'
      if(t.isVideoTrack())return 'Video · '+codec+' · '+await t.getDisplayWidth()+' × '+await t.getDisplayHeight()
      return t.type+' · '+codec
    }))}
  }finally{input.dispose()}
}
