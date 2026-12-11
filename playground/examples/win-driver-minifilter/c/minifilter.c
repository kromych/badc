/* Windows File System Minifilter Driver (.sys).
 *
 * Registers with Filter Manager (fltmgr.sys) to intercept file system I/O,
 * with SEH guards and verbose DbgPrintEx tracing:
 *   - Pre-Create: queries & parses the normalized file path via
 *     FltGetFileNameInformation / FltParseFileNameInformation inside an SEH
 *     __try/__finally guard so FltReleaseFileNameInformation never leaks
 *   - Post-Create: logs completion IoStatus and FileObject pointer
 *   - Pre-Write & Pre-SetInformation: inspect Iopb safely under __try/__except
 *   - InstanceSetup: attaches to NTFS/FAT/exFAT/ReFS volumes and skips others
 *   - FilterUnload: unregisters cleanly when stopped via `fltmc unload`
 *
 * Imports resolve directly against ntoskrnl.exe and fltmgr.sys. */

#pragma subsystem(driver)
#pragma entrypoint(DriverEntry)

#include <excpt.h>
#include <stddef.h>
#include <stdint.h>

typedef int32_t NTSTATUS;
typedef uint8_t BOOLEAN;
typedef uint16_t WCHAR;

#define STATUS_SUCCESS                  ((NTSTATUS)0x00000000L)
#define STATUS_FLT_DO_NOT_ATTACH        ((NTSTATUS)0xC01C000FL)
#define NT_SUCCESS(s)                   ((NTSTATUS)(s) >= 0)

#define IRP_MJ_CREATE                   0x00u
#define IRP_MJ_WRITE                    0x04u
#define IRP_MJ_SET_INFORMATION          0x06u
#define IRP_MJ_OPERATION_END            0x80u

#define FLT_REGISTRATION_VERSION_0203   0x0203u
#define FLT_PREOP_SUCCESS_WITH_CALLBACK 0
#define FLT_PREOP_SUCCESS_NO_CALLBACK   1
#define FLT_POSTOP_FINISHED_PROCESSING  0

#define FLT_FILE_NAME_NORMALIZED        0x01u
#define FLT_FILE_NAME_QUERY_DEFAULT     0x0100u

#define FLT_FSTYPE_NTFS                 2
#define FLT_FSTYPE_FAT                  3
#define FLT_FSTYPE_EXFAT                20
#define FLT_FSTYPE_REFS                 24

#define DPFLTR_IHVDRIVER_ID             77u
#define DPFLTR_ERROR_LEVEL              0u
#define DPFLTR_WARNING_LEVEL            1u
#define DPFLTR_TRACE_LEVEL              2u
#define DPFLTR_INFO_LEVEL               3u

typedef struct _UNICODE_STRING {
    uint16_t Length;
    uint16_t MaximumLength;
    WCHAR   *Buffer;
} UNICODE_STRING;

typedef struct _IO_STATUS_BLOCK {
    union {
        NTSTATUS Status;
        void    *Pointer;
    };
    uintptr_t Information;
} IO_STATUS_BLOCK;

typedef void *PDRIVER_OBJECT;
typedef void *PFLT_FILTER;
typedef void *PFLT_INSTANCE;
typedef void *PFLT_VOLUME;
typedef void *PFILE_OBJECT;

typedef struct _FLT_RELATED_OBJECTS {
    uint16_t      Size;
    uint16_t      TransactionContext;
    PFLT_FILTER   Filter;
    PFLT_VOLUME   Volume;
    PFLT_INSTANCE Instance;
    PFILE_OBJECT  FileObject;
    void         *Transaction;
} FLT_RELATED_OBJECTS;

typedef struct _FLT_IO_PARAMETER_BLOCK {
    uint32_t      IrpFlags;
    uint8_t       MajorFunction;
    uint8_t       MinorFunction;
    uint8_t       OperationFlags;
    uint8_t       Reserved;
    PFILE_OBJECT  TargetFileObject;
    PFLT_INSTANCE TargetInstance;
    uint64_t      Parameters[6];
} FLT_IO_PARAMETER_BLOCK;

typedef struct _FLT_CALLBACK_DATA {
    uint32_t                Flags;
    void                   *Thread;
    FLT_IO_PARAMETER_BLOCK *Iopb;
    IO_STATUS_BLOCK         IoStatus;
    void                   *TagData;
    void                   *QueueContext[4];
    int8_t                  RequestorMode;
} FLT_CALLBACK_DATA;

typedef struct _FLT_FILE_NAME_INFORMATION {
    uint16_t       Size;
    uint16_t       NamesParsed;
    uint32_t       Format;
    UNICODE_STRING Name;
    UNICODE_STRING Volume;
    UNICODE_STRING Share;
    UNICODE_STRING Extension;
    UNICODE_STRING Stream;
    UNICODE_STRING FinalComponent;
    UNICODE_STRING ParentDir;
} FLT_FILE_NAME_INFORMATION;

typedef int32_t (*PFLT_PRE_OPERATION_CALLBACK)(
    FLT_CALLBACK_DATA *Data,
    const FLT_RELATED_OBJECTS *FltObjects,
    void **CompletionContext);

typedef int32_t (*PFLT_POST_OPERATION_CALLBACK)(
    FLT_CALLBACK_DATA *Data,
    const FLT_RELATED_OBJECTS *FltObjects,
    void *CompletionContext,
    uint32_t Flags);

typedef NTSTATUS (*PFLT_FILTER_UNLOAD_CALLBACK)(uint32_t Flags);
typedef NTSTATUS (*PFLT_INSTANCE_SETUP_CALLBACK)(
    const FLT_RELATED_OBJECTS *FltObjects,
    uint32_t Flags,
    uint32_t VolumeDeviceType,
    int32_t VolumeFilesystemType);
typedef NTSTATUS (*PFLT_INSTANCE_QUERY_TEARDOWN_CALLBACK)(
    const FLT_RELATED_OBJECTS *FltObjects,
    uint32_t Flags);
typedef void (*PFLT_INSTANCE_TEARDOWN_CALLBACK)(
    const FLT_RELATED_OBJECTS *FltObjects,
    uint32_t Flags);

typedef struct _FLT_OPERATION_REGISTRATION {
    uint8_t                      MajorFunction;
    uint32_t                     Flags;
    PFLT_PRE_OPERATION_CALLBACK  PreOperation;
    PFLT_POST_OPERATION_CALLBACK PostOperation;
    void                        *Reserved1;
} FLT_OPERATION_REGISTRATION;

typedef struct _FLT_REGISTRATION {
    uint16_t                              Size;
    uint16_t                              Version;
    uint32_t                              Flags;
    const void                           *ContextRegistration;
    const FLT_OPERATION_REGISTRATION     *OperationRegistration;
    PFLT_FILTER_UNLOAD_CALLBACK           FilterUnloadCallback;
    PFLT_INSTANCE_SETUP_CALLBACK          InstanceSetupCallback;
    PFLT_INSTANCE_QUERY_TEARDOWN_CALLBACK InstanceQueryTeardownCallback;
    PFLT_INSTANCE_TEARDOWN_CALLBACK       InstanceTeardownStartCallback;
    PFLT_INSTANCE_TEARDOWN_CALLBACK       InstanceTeardownCompleteCallback;
    void                                 *GenerateFileNameCallback;
    void                                 *NormalizeNameComponentCallback;
    void                                 *NormalizeContextCleanupCallback;
    void                                 *TransactionNotificationCallback;
    void                                 *NormalizeNameComponentExCallback;
    void                                 *SectionNotificationCallback;
} FLT_REGISTRATION;

_Static_assert(sizeof(FLT_OPERATION_REGISTRATION) == 0x20, "sizeof(FLT_OPERATION_REGISTRATION)");
_Static_assert(sizeof(FLT_REGISTRATION) == 0x70, "sizeof(FLT_REGISTRATION)");
_Static_assert(offsetof(FLT_CALLBACK_DATA, IoStatus) == 0x18, "FLT_CALLBACK_DATA.IoStatus");
_Static_assert(offsetof(FLT_FILE_NAME_INFORMATION, FinalComponent) == 0x58, "FLT_FILE_NAME_INFORMATION.FinalComponent");

#pragma dylib(ntoskrnl, "ntoskrnl.exe")
#pragma binding(ntoskrnl::DbgPrintEx, "DbgPrintEx")
uint32_t DbgPrintEx(uint32_t ComponentId, uint32_t Level, const char *Format, ...);

#pragma dylib(fltmgr, "fltmgr.sys")
#pragma binding(fltmgr::FltRegisterFilter, "FltRegisterFilter")
#pragma binding(fltmgr::FltStartFiltering, "FltStartFiltering")
#pragma binding(fltmgr::FltUnregisterFilter, "FltUnregisterFilter")
#pragma binding(fltmgr::FltGetFileNameInformation, "FltGetFileNameInformation")
#pragma binding(fltmgr::FltParseFileNameInformation, "FltParseFileNameInformation")
#pragma binding(fltmgr::FltReleaseFileNameInformation, "FltReleaseFileNameInformation")

NTSTATUS FltRegisterFilter(PDRIVER_OBJECT Driver, const FLT_REGISTRATION *Registration,
                           PFLT_FILTER *RetFilter);
NTSTATUS FltStartFiltering(PFLT_FILTER Filter);
void     FltUnregisterFilter(PFLT_FILTER Filter);
NTSTATUS FltGetFileNameInformation(FLT_CALLBACK_DATA *CallbackData, uint32_t NameOptions,
                                   FLT_FILE_NAME_INFORMATION **FileNameInformation);
NTSTATUS FltParseFileNameInformation(FLT_FILE_NAME_INFORMATION *FileNameInformation);
void     FltReleaseFileNameInformation(FLT_FILE_NAME_INFORMATION *FileNameInformation);

static PFLT_FILTER g_FilterHandle = NULL;
static volatile uint64_t g_CreateCount = 0;
static volatile uint64_t g_WriteCount = 0;
static volatile uint64_t g_SetInfoCount = 0;

static int32_t MiniPreCreate(FLT_CALLBACK_DATA *Data,
                             const FLT_RELATED_OBJECTS *FltObjects,
                             void **CompletionContext) {
    *CompletionContext = NULL;
    uint64_t seq = ++g_CreateCount;
    FLT_FILE_NAME_INFORMATION *nameInfo = NULL;

    __try {
        __try {
            NTSTATUS st = FltGetFileNameInformation(
                Data, FLT_FILE_NAME_NORMALIZED | FLT_FILE_NAME_QUERY_DEFAULT, &nameInfo);
            if (!NT_SUCCESS(st) || !nameInfo) {
                DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_TRACE_LEVEL,
                           "badc-miniflt: pre-create #%llu name query skipped (status=0x%08X)\n",
                           (unsigned long long)seq, (unsigned int)st);
                __leave;
            }
            st = FltParseFileNameInformation(nameInfo);
            if (NT_SUCCESS(st)) {
                DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_INFO_LEVEL,
                           "badc-miniflt: pre-create #%llu fo=%p vol=%wZ name=%wZ ext=%wZ\n",
                           (unsigned long long)seq, FltObjects->FileObject,
                           &nameInfo->Volume, &nameInfo->Name, &nameInfo->Extension);
            } else {
                DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_WARNING_LEVEL,
                           "badc-miniflt: pre-create #%llu FltParseFileNameInformation=0x%08X\n",
                           (unsigned long long)seq, (unsigned int)st);
            }
        } __except (EXCEPTION_EXECUTE_HANDLER) {
            DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_ERROR_LEVEL,
                       "badc-miniflt: exception 0x%08lX in MiniPreCreate #%llu\n",
                       GetExceptionCode(), (unsigned long long)seq);
        }
    } __finally {
        if (nameInfo) {
            FltReleaseFileNameInformation(nameInfo);
        }
    }
    return FLT_PREOP_SUCCESS_WITH_CALLBACK;
}

static int32_t MiniPostCreate(FLT_CALLBACK_DATA *Data,
                              const FLT_RELATED_OBJECTS *FltObjects,
                              void *CompletionContext,
                              uint32_t Flags) {
    (void)CompletionContext;
    (void)Flags;
    if (NT_SUCCESS(Data->IoStatus.Status)) {
        DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_TRACE_LEVEL,
                   "badc-miniflt: post-create OK fo=%p info=%llu\n",
                   FltObjects->FileObject, (unsigned long long)Data->IoStatus.Information);
    } else {
        DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_INFO_LEVEL,
                   "badc-miniflt: post-create fo=%p status=0x%08X\n",
                   FltObjects->FileObject, (unsigned int)Data->IoStatus.Status);
    }
    return FLT_POSTOP_FINISHED_PROCESSING;
}

static int32_t MiniPreWrite(FLT_CALLBACK_DATA *Data,
                            const FLT_RELATED_OBJECTS *FltObjects,
                            void **CompletionContext) {
    (void)CompletionContext;
    uint64_t seq = ++g_WriteCount;
    __try {
        uint32_t writeLen = Data->Iopb ? (uint32_t)Data->Iopb->Parameters[0] : 0u;
        DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_TRACE_LEVEL,
                   "badc-miniflt: pre-write #%llu fo=%p len=%u\n",
                   (unsigned long long)seq, FltObjects->FileObject, writeLen);
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_ERROR_LEVEL,
                   "badc-miniflt: exception 0x%08lX in MiniPreWrite\n",
                   GetExceptionCode());
    }
    return FLT_PREOP_SUCCESS_NO_CALLBACK;
}

static int32_t MiniPreSetInfo(FLT_CALLBACK_DATA *Data,
                              const FLT_RELATED_OBJECTS *FltObjects,
                              void **CompletionContext) {
    (void)CompletionContext;
    uint64_t seq = ++g_SetInfoCount;
    __try {
        uint32_t infoClass = Data->Iopb ? (uint32_t)(Data->Iopb->Parameters[1] & 0xFFFFFFFFu) : 0u;
        DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_TRACE_LEVEL,
                   "badc-miniflt: pre-setinfo #%llu fo=%p class=%u\n",
                   (unsigned long long)seq, FltObjects->FileObject, infoClass);
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_ERROR_LEVEL,
                   "badc-miniflt: exception 0x%08lX in MiniPreSetInfo\n",
                   GetExceptionCode());
    }
    return FLT_PREOP_SUCCESS_NO_CALLBACK;
}

static NTSTATUS MiniInstanceSetup(const FLT_RELATED_OBJECTS *FltObjects,
                                  uint32_t Flags,
                                  uint32_t VolumeDeviceType,
                                  int32_t VolumeFilesystemType) {
    if (VolumeFilesystemType == FLT_FSTYPE_NTFS ||
        VolumeFilesystemType == FLT_FSTYPE_FAT ||
        VolumeFilesystemType == FLT_FSTYPE_EXFAT ||
        VolumeFilesystemType == FLT_FSTYPE_REFS) {
        DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_INFO_LEVEL,
                   "badc-miniflt: attaching instance=%p vol=%p fsType=%d devType=0x%X flags=0x%X\n",
                   FltObjects->Instance, FltObjects->Volume,
                   VolumeFilesystemType, VolumeDeviceType, Flags);
        return STATUS_SUCCESS;
    }
    DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_INFO_LEVEL,
               "badc-miniflt: skipping volume=%p unsupported fsType=%d\n",
               FltObjects->Volume, VolumeFilesystemType);
    return STATUS_FLT_DO_NOT_ATTACH;
}

static NTSTATUS MiniInstanceQueryTeardown(const FLT_RELATED_OBJECTS *FltObjects, uint32_t Flags) {
    DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_INFO_LEVEL,
               "badc-miniflt: InstanceQueryTeardown instance=%p flags=0x%X\n",
               FltObjects->Instance, Flags);
    return STATUS_SUCCESS;
}

static NTSTATUS MiniUnload(uint32_t Flags) {
    DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_INFO_LEVEL,
               "badc-miniflt: unloading flags=0x%X (creates=%llu writes=%llu setinfo=%llu)\n",
               Flags,
               (unsigned long long)g_CreateCount,
               (unsigned long long)g_WriteCount,
               (unsigned long long)g_SetInfoCount);
    if (g_FilterHandle) {
        FltUnregisterFilter(g_FilterHandle);
        g_FilterHandle = NULL;
    }
    return STATUS_SUCCESS;
}

static const FLT_OPERATION_REGISTRATION g_Callbacks[] = {
    { IRP_MJ_CREATE,          0, MiniPreCreate,  MiniPostCreate, NULL },
    { IRP_MJ_WRITE,           0, MiniPreWrite,   NULL,           NULL },
    { IRP_MJ_SET_INFORMATION, 0, MiniPreSetInfo, NULL,           NULL },
    { IRP_MJ_OPERATION_END,   0, NULL,           NULL,           NULL },
};

static const FLT_REGISTRATION g_FilterRegistration = {
    (uint16_t)sizeof(FLT_REGISTRATION),
    FLT_REGISTRATION_VERSION_0203,
    0,
    NULL,
    g_Callbacks,
    MiniUnload,
    MiniInstanceSetup,
    MiniInstanceQueryTeardown,
    NULL,
    NULL,
    NULL,
    NULL,
    NULL,
    NULL,
    NULL,
    NULL,
};

NTSTATUS DriverEntry(PDRIVER_OBJECT DriverObject, UNICODE_STRING *RegistryPath) {
    DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_INFO_LEVEL,
               "badc-miniflt: DriverEntry (drv=%p reg=%wZ)\n", DriverObject, RegistryPath);
    NTSTATUS st = FltRegisterFilter(DriverObject, &g_FilterRegistration, &g_FilterHandle);
    if (!NT_SUCCESS(st)) {
        DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_ERROR_LEVEL,
                   "badc-miniflt: FltRegisterFilter failed (status=0x%08X)\n", (unsigned int)st);
        return st;
    }
    st = FltStartFiltering(g_FilterHandle);
    if (!NT_SUCCESS(st)) {
        DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_ERROR_LEVEL,
                   "badc-miniflt: FltStartFiltering failed (status=0x%08X)\n", (unsigned int)st);
        FltUnregisterFilter(g_FilterHandle);
        g_FilterHandle = NULL;
        return st;
    }
    DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_INFO_LEVEL,
               "badc-miniflt: filtering started (handle=%p)\n", g_FilterHandle);
    return STATUS_SUCCESS;
}
