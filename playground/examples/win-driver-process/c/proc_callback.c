/* Windows Process, Thread & Image-Load Callback Driver (.sys).
 *
 * Registers kernel notification callbacks with the Process Manager (Ps),
 * with SEH guards and verbose DbgPrintEx tracing:
 *   - DriverEntry uses __try/__finally to roll back partial registrations
 *     cleanly if any PsSet* call fails
 *   - OnProcessNotify & OnImageLoadNotify wrap UNICODE_STRING / struct
 *     inspection in __try/__except (EXCEPTION_EXECUTE_HANDLER) so unexpected
 *     faults log GetExceptionCode() instead of bugchecking
 *   - Demonstrates process launch vetoing via CreationStatus = STATUS_ACCESS_DENIED
 *   - DriverUnload removes every callback in reverse order.
 *
 * Note: Windows requires IMAGE_DLLCHARACTERISTICS_FORCE_INTEGRITY
 * (`/INTEGRITYCHECK`) on drivers calling PsSetCreateProcessNotifyRoutineEx.
 * Imports resolve directly against ntoskrnl.exe. */

#pragma subsystem(driver)
#pragma entrypoint(DriverEntry)

#include <excpt.h>
#include <stddef.h>
#include <stdint.h>

typedef int32_t NTSTATUS;
typedef uint8_t BOOLEAN;
typedef uint16_t WCHAR;
typedef void *HANDLE;
typedef void *PEPROCESS;

#define STATUS_SUCCESS         ((NTSTATUS)0x00000000L)
#define STATUS_ACCESS_DENIED   ((NTSTATUS)0xC0000022L)
#define NT_SUCCESS(s)          ((NTSTATUS)(s) >= 0)

#define IMAGE_PROP_SYSTEM_MODE (1u << 8)

#define DPFLTR_IHVDRIVER_ID    77u
#define DPFLTR_ERROR_LEVEL     0u
#define DPFLTR_WARNING_LEVEL   1u
#define DPFLTR_TRACE_LEVEL     2u
#define DPFLTR_INFO_LEVEL      3u

typedef struct _UNICODE_STRING {
    uint16_t Length;
    uint16_t MaximumLength;
    WCHAR   *Buffer;
} UNICODE_STRING;

typedef struct _CLIENT_ID {
    HANDLE UniqueProcess;
    HANDLE UniqueThread;
} CLIENT_ID;

typedef struct _DRIVER_OBJECT DRIVER_OBJECT;
typedef void (*PDRIVER_UNLOAD)(DRIVER_OBJECT *DriverObject);

struct _DRIVER_OBJECT {
    char           _header_pad[0x68];
    PDRIVER_UNLOAD DriverUnload;
};

typedef struct _PS_CREATE_NOTIFY_INFO {
    size_t                Size;
    uint32_t              Flags;
    uint32_t              _pad;
    HANDLE                ParentProcessId;
    CLIENT_ID             CreatingThreadId;
    void                 *FileObject;
    const UNICODE_STRING *ImageFileName;
    const UNICODE_STRING *CommandLine;
    NTSTATUS              CreationStatus;
} PS_CREATE_NOTIFY_INFO;

typedef struct _IMAGE_INFO {
    uint32_t Properties;
    uint32_t _pad0;
    void    *ImageBase;
    uint32_t ImageSelector;
    uint32_t _pad1;
    size_t   ImageSize;
    uint32_t ImageSectionNumber;
} IMAGE_INFO;

typedef void (*PCREATE_PROCESS_NOTIFY_ROUTINE_EX)(
    PEPROCESS Process,
    HANDLE ProcessId,
    PS_CREATE_NOTIFY_INFO *CreateInfo);

typedef void (*PCREATE_THREAD_NOTIFY_ROUTINE)(
    HANDLE ProcessId,
    HANDLE ThreadId,
    BOOLEAN Create);

typedef void (*PLOAD_IMAGE_NOTIFY_ROUTINE)(
    UNICODE_STRING *FullImageName,
    HANDLE ProcessId,
    IMAGE_INFO *ImageInfo);

_Static_assert(offsetof(DRIVER_OBJECT, DriverUnload) == 0x68, "DRIVER_OBJECT.DriverUnload");
_Static_assert(offsetof(PS_CREATE_NOTIFY_INFO, ParentProcessId) == 0x10, "ParentProcessId");
_Static_assert(offsetof(PS_CREATE_NOTIFY_INFO, ImageFileName) == 0x30, "ImageFileName");
_Static_assert(offsetof(PS_CREATE_NOTIFY_INFO, CommandLine) == 0x38, "CommandLine");
_Static_assert(offsetof(PS_CREATE_NOTIFY_INFO, CreationStatus) == 0x40, "CreationStatus");
_Static_assert(sizeof(PS_CREATE_NOTIFY_INFO) == 0x48, "sizeof(PS_CREATE_NOTIFY_INFO)");
_Static_assert(offsetof(IMAGE_INFO, ImageBase) == 0x08, "IMAGE_INFO.ImageBase");
_Static_assert(offsetof(IMAGE_INFO, ImageSize) == 0x18, "IMAGE_INFO.ImageSize");

#pragma dylib(ntoskrnl, "ntoskrnl.exe")
#pragma binding(ntoskrnl::PsSetCreateProcessNotifyRoutineEx, "PsSetCreateProcessNotifyRoutineEx")
#pragma binding(ntoskrnl::PsSetCreateThreadNotifyRoutine, "PsSetCreateThreadNotifyRoutine")
#pragma binding(ntoskrnl::PsRemoveCreateThreadNotifyRoutine, "PsRemoveCreateThreadNotifyRoutine")
#pragma binding(ntoskrnl::PsSetLoadImageNotifyRoutine, "PsSetLoadImageNotifyRoutine")
#pragma binding(ntoskrnl::PsRemoveLoadImageNotifyRoutine, "PsRemoveLoadImageNotifyRoutine")
#pragma binding(ntoskrnl::DbgPrintEx, "DbgPrintEx")

NTSTATUS PsSetCreateProcessNotifyRoutineEx(PCREATE_PROCESS_NOTIFY_ROUTINE_EX NotifyRoutine,
                                           BOOLEAN Remove);
NTSTATUS PsSetCreateThreadNotifyRoutine(PCREATE_THREAD_NOTIFY_ROUTINE NotifyRoutine);
NTSTATUS PsRemoveCreateThreadNotifyRoutine(PCREATE_THREAD_NOTIFY_ROUTINE NotifyRoutine);
NTSTATUS PsSetLoadImageNotifyRoutine(PLOAD_IMAGE_NOTIFY_ROUTINE NotifyRoutine);
NTSTATUS PsRemoveLoadImageNotifyRoutine(PLOAD_IMAGE_NOTIFY_ROUTINE NotifyRoutine);
uint32_t DbgPrintEx(uint32_t ComponentId, uint32_t Level, const char *Format, ...);

static volatile uint64_t g_ProcsStarted = 0;
static volatile uint64_t g_ProcsExited = 0;
static volatile uint64_t g_ProcsBlocked = 0;
static volatile uint64_t g_ThreadsCreated = 0;
static volatile uint64_t g_ThreadsExited = 0;
static volatile uint64_t g_ImagesLoaded = 0;

static WCHAR ascii_lower(WCHAR c) {
    return (c >= L'A' && c <= L'Z') ? (WCHAR)(c + (L'a' - L'A')) : c;
}

static int ustr_ends_with_ci(const UNICODE_STRING *us, const WCHAR *suffix) {
    if (!us || !us->Buffer) return 0;
    size_t len = us->Length / sizeof(WCHAR);
    size_t slen = 0;
    while (suffix[slen] != 0) slen++;
    if (slen > len) return 0;
    for (size_t i = 0; i < slen; i++) {
        if (ascii_lower(us->Buffer[len - slen + i]) != ascii_lower(suffix[i])) return 0;
    }
    return 1;
}

static void OnProcessNotify(PEPROCESS Process, HANDLE ProcessId,
                            PS_CREATE_NOTIFY_INFO *CreateInfo) {
    (void)Process;
    if (!CreateInfo) {
        g_ProcsExited++;
        DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_INFO_LEVEL,
                   "badc-proc: EXIT pid=%llu (total_exits=%llu)\n",
                   (unsigned long long)(uintptr_t)ProcessId,
                   (unsigned long long)g_ProcsExited);
        return;
    }

    g_ProcsStarted++;
    __try {
        /* Example policy hook: veto launch of a sample blocked executable name. */
        if (CreateInfo->ImageFileName &&
            ustr_ends_with_ci(CreateInfo->ImageFileName, L"\\badc_blocked_demo.exe")) {
            g_ProcsBlocked++;
            CreateInfo->CreationStatus = STATUS_ACCESS_DENIED;
            DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_WARNING_LEVEL,
                       "badc-proc: BLOCK pid=%llu ppid=%llu image=%wZ\n",
                       (unsigned long long)(uintptr_t)ProcessId,
                       (unsigned long long)(uintptr_t)CreateInfo->ParentProcessId,
                       CreateInfo->ImageFileName);
            __leave;
        }

        DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_INFO_LEVEL,
                   "badc-proc: START pid=%llu ppid=%llu creator_tid=%llu image=%wZ cmd=%wZ\n",
                   (unsigned long long)(uintptr_t)ProcessId,
                   (unsigned long long)(uintptr_t)CreateInfo->ParentProcessId,
                   (unsigned long long)(uintptr_t)CreateInfo->CreatingThreadId.UniqueThread,
                   CreateInfo->ImageFileName, CreateInfo->CommandLine);
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_ERROR_LEVEL,
                   "badc-proc: exception 0x%08lX inspecting CreateInfo for pid=%llu\n",
                   GetExceptionCode(), (unsigned long long)(uintptr_t)ProcessId);
    }
}

static void OnThreadNotify(HANDLE ProcessId, HANDLE ThreadId, BOOLEAN Create) {
    if (Create) {
        g_ThreadsCreated++;
        DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_TRACE_LEVEL,
                   "badc-proc: THREAD CREATE pid=%llu tid=%llu\n",
                   (unsigned long long)(uintptr_t)ProcessId,
                   (unsigned long long)(uintptr_t)ThreadId);
    } else {
        g_ThreadsExited++;
        DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_TRACE_LEVEL,
                   "badc-proc: THREAD EXIT pid=%llu tid=%llu\n",
                   (unsigned long long)(uintptr_t)ProcessId,
                   (unsigned long long)(uintptr_t)ThreadId);
    }
}

static void OnImageLoadNotify(UNICODE_STRING *FullImageName, HANDLE ProcessId,
                              IMAGE_INFO *ImageInfo) {
    g_ImagesLoaded++;
    __try {
        if (ImageInfo && FullImageName) {
            int isKernel = (ImageInfo->Properties & IMAGE_PROP_SYSTEM_MODE) != 0;
            DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_INFO_LEVEL,
                       "badc-proc: IMAGE(%s) pid=%llu base=%p size=0x%zX %wZ\n",
                       isKernel ? "km" : "um",
                       (unsigned long long)(uintptr_t)ProcessId,
                       ImageInfo->ImageBase, ImageInfo->ImageSize, FullImageName);
        }
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_ERROR_LEVEL,
                   "badc-proc: exception 0x%08lX inspecting image load for pid=%llu\n",
                   GetExceptionCode(), (unsigned long long)(uintptr_t)ProcessId);
    }
}

static void ProcDriverUnload(DRIVER_OBJECT *DriverObject) {
    (void)DriverObject;
    NTSTATUS stImg = PsRemoveLoadImageNotifyRoutine(OnImageLoadNotify);
    NTSTATUS stThr = PsRemoveCreateThreadNotifyRoutine(OnThreadNotify);
    NTSTATUS stPrc = PsSetCreateProcessNotifyRoutineEx(OnProcessNotify, 1);
    DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_INFO_LEVEL,
               "badc-proc: unloaded (rmImg=0x%08X rmThr=0x%08X rmPrc=0x%08X "
               "start=%llu exit=%llu block=%llu thr+=%llu thr-=%llu img=%llu)\n",
               (unsigned int)stImg, (unsigned int)stThr, (unsigned int)stPrc,
               (unsigned long long)g_ProcsStarted,
               (unsigned long long)g_ProcsExited,
               (unsigned long long)g_ProcsBlocked,
               (unsigned long long)g_ThreadsCreated,
               (unsigned long long)g_ThreadsExited,
               (unsigned long long)g_ImagesLoaded);
}

NTSTATUS DriverEntry(DRIVER_OBJECT *DriverObject, UNICODE_STRING *RegistryPath) {
    DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_INFO_LEVEL,
               "badc-proc: DriverEntry (drv=%p reg=%wZ)\n", DriverObject, RegistryPath);

    NTSTATUS st = STATUS_SUCCESS;
    BOOLEAN regProc = 0, regThread = 0, regImage = 0;

    __try {
        st = PsSetCreateProcessNotifyRoutineEx(OnProcessNotify, 0);
        if (!NT_SUCCESS(st)) {
            DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_ERROR_LEVEL,
                       "badc-proc: PsSetCreateProcessNotifyRoutineEx failed (0x%08X)\n",
                       (unsigned int)st);
            __leave;
        }
        regProc = 1;

        st = PsSetCreateThreadNotifyRoutine(OnThreadNotify);
        if (!NT_SUCCESS(st)) {
            DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_ERROR_LEVEL,
                       "badc-proc: PsSetCreateThreadNotifyRoutine failed (0x%08X)\n",
                       (unsigned int)st);
            __leave;
        }
        regThread = 1;

        st = PsSetLoadImageNotifyRoutine(OnImageLoadNotify);
        if (!NT_SUCCESS(st)) {
            DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_ERROR_LEVEL,
                       "badc-proc: PsSetLoadImageNotifyRoutine failed (0x%08X)\n",
                       (unsigned int)st);
            __leave;
        }
        regImage = 1;

        DriverObject->DriverUnload = ProcDriverUnload;
        DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_INFO_LEVEL,
                   "badc-proc: process, thread, and image callbacks active\n");
    } __finally {
        if (!NT_SUCCESS(st) || AbnormalTermination()) {
            DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_WARNING_LEVEL,
                       "badc-proc: rolling back callbacks (status=0x%08X)\n",
                       (unsigned int)st);
            if (regImage) PsRemoveLoadImageNotifyRoutine(OnImageLoadNotify);
            if (regThread) PsRemoveCreateThreadNotifyRoutine(OnThreadNotify);
            if (regProc) PsSetCreateProcessNotifyRoutineEx(OnProcessNotify, 1);
        }
    }
    return st;
}
