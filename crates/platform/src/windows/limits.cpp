#define WIN32_LEAN_AND_MEAN
#include <windows.h>

// Keep the only job handle in the parent. The child waits for its plan on stdin.
extern "C" DWORD omni_bound_worker(HANDLE process, SIZE_T bytes, DWORD rate, HANDLE* out) {
    HANDLE job = CreateJobObjectW(nullptr, nullptr);
    if (!job) return GetLastError();
    auto fail = [job](DWORD error) { CloseHandle(job); return error; };
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION limit{};
    limit.BasicLimitInformation.LimitFlags =
        JOB_OBJECT_LIMIT_ACTIVE_PROCESS | JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
    limit.BasicLimitInformation.ActiveProcessLimit = 1;
    if (bytes) {
        limit.BasicLimitInformation.LimitFlags |= JOB_OBJECT_LIMIT_PROCESS_MEMORY;
        limit.ProcessMemoryLimit = bytes;
    }
    if (!SetInformationJobObject(job, JobObjectExtendedLimitInformation, &limit, sizeof(limit)))
        return fail(GetLastError());
    JOBOBJECT_CPU_RATE_CONTROL_INFORMATION cpu{};
    if (rate) {
        cpu.ControlFlags = JOB_OBJECT_CPU_RATE_CONTROL_ENABLE | JOB_OBJECT_CPU_RATE_CONTROL_HARD_CAP;
        cpu.CpuRate = rate;
        if (!SetInformationJobObject(job, JobObjectCpuRateControlInformation, &cpu, sizeof(cpu)))
            return fail(GetLastError());
    }
    if (!AssignProcessToJobObject(job, process)) return fail(GetLastError());
    // Read back both limits and membership before permitting any work.
    BOOL member = FALSE;
    if (!IsProcessInJob(process, job, &member)) return fail(GetLastError());
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION actual{};
    if (!QueryInformationJobObject(job, JobObjectExtendedLimitInformation, &actual, sizeof(actual), nullptr))
        return fail(GetLastError());
    DWORD flags = limit.BasicLimitInformation.LimitFlags;
    if (!member || (actual.BasicLimitInformation.LimitFlags & flags) != flags ||
        actual.BasicLimitInformation.ActiveProcessLimit != 1 ||
        (bytes && actual.ProcessMemoryLimit != bytes)) return fail(ERROR_INVALID_DATA);
    if (rate) {
        JOBOBJECT_CPU_RATE_CONTROL_INFORMATION applied{};
        if (!QueryInformationJobObject(job, JobObjectCpuRateControlInformation, &applied, sizeof(applied), nullptr))
            return fail(GetLastError());
        if ((applied.ControlFlags & cpu.ControlFlags) != cpu.ControlFlags || applied.CpuRate != rate)
            return fail(ERROR_INVALID_DATA);
    }
    *out = job;
    return ERROR_SUCCESS;
}
