/* Windows WDM Plug and Play (PnP) Function Driver (.sys).
 *
 * Demonstrates the core WDM PnP device stack lifecycle with SEH guards and
 * verbose DbgPrintEx tracing (kernel imports bind directly to ntoskrnl.exe):
 *   - DriverEntry registers AddDevice, DriverUnload, and IRP_MJ_{PNP,POWER,...}
 *   - PnpAddDevice creates an FDO, initializes an IO_REMOVE_LOCK, attaches to
 *     the PDO stack, and registers a PnP device interface GUID
 *   - PnpDispatch uses __try/__finally to guarantee IoReleaseRemoveLockEx runs
 *     on every non-REMOVE exit path (including __leave or exceptions)
 *   - IRP_MN_START_DEVICE forwards synchronously via a KEVENT completion
 *     routine before enabling the device interface
 *   - IRP_MN_STOP_DEVICE / QUERY_REMOVE / SURPRISE_REMOVAL / REMOVE_DEVICE
 *     drain active I/O via IoReleaseRemoveLockAndWaitEx, detach, and delete FDO
 *   - IRP_MJ_POWER forwards power IRPs via PoStartNextPowerIrp / PoCallDriver
 *
 * Build & download as Windows Driver (.sys) for Windows x64 or ARM64. */

#pragma subsystem(driver)
#pragma entrypoint(DriverEntry)

#include <excpt.h>
#include <stddef.h>
#include <stdint.h>

typedef int32_t NTSTATUS;
typedef uint8_t BOOLEAN;
typedef int8_t CCHAR;
typedef uint16_t WCHAR;

#define STATUS_SUCCESS                  ((NTSTATUS)0x00000000L)
#define STATUS_PENDING                  ((NTSTATUS)0x00000103L)
#define STATUS_MORE_PROCESSING_REQUIRED ((NTSTATUS)0xC0000016L)
#define STATUS_DELETE_PENDING           ((NTSTATUS)0xC0000056L)
#define STATUS_NO_SUCH_DEVICE           ((NTSTATUS)0xC000000EL)
#define NT_SUCCESS(s)                   ((NTSTATUS)(s) >= 0)

#define FILE_DEVICE_UNKNOWN             0x00000022u
#define FILE_DEVICE_SECURE_OPEN         0x00000100u
#define DO_BUFFERED_IO                  0x00000004u
#define DO_DEVICE_INITIALIZING          0x00000080u
#define DO_POWER_PAGABLE                0x00002000u

#define IRP_MJ_CREATE                   0x00u
#define IRP_MJ_CLOSE                    0x02u
#define IRP_MJ_POWER                    0x16u
#define IRP_MJ_SYSTEM_CONTROL           0x17u
#define IRP_MJ_PNP                      0x1Bu
#define IRP_MJ_MAXIMUM_FUNCTION         0x1Bu

#define IRP_MN_START_DEVICE             0x00u
#define IRP_MN_QUERY_REMOVE_DEVICE      0x01u
#define IRP_MN_REMOVE_DEVICE            0x02u
#define IRP_MN_CANCEL_REMOVE_DEVICE     0x03u
#define IRP_MN_STOP_DEVICE              0x04u
#define IRP_MN_QUERY_STOP_DEVICE        0x05u
#define IRP_MN_CANCEL_STOP_DEVICE       0x06u
#define IRP_MN_SURPRISE_REMOVAL         0x17u

#define SL_INVOKE_ON_CANCEL             0x20u
#define SL_INVOKE_ON_SUCCESS            0x40u
#define SL_INVOKE_ON_ERROR              0x80u

#define IO_NO_INCREMENT                 ((CCHAR)0)
#define NotificationEvent               0
#define Executive                       0
#define KernelMode                      ((CCHAR)0)

#define DPFLTR_IHVDRIVER_ID             77u
#define DPFLTR_ERROR_LEVEL              0u
#define DPFLTR_WARNING_LEVEL            1u
#define DPFLTR_TRACE_LEVEL              2u
#define DPFLTR_INFO_LEVEL               3u

typedef struct _GUID {
    uint32_t Data1;
    uint16_t Data2;
    uint16_t Data3;
    uint8_t  Data4[8];
} GUID;

typedef struct _UNICODE_STRING {
    uint16_t Length;
    uint16_t MaximumLength;
    WCHAR   *Buffer;
} UNICODE_STRING;

typedef struct _LIST_ENTRY {
    struct _LIST_ENTRY *Flink;
    struct _LIST_ENTRY *Blink;
} LIST_ENTRY;

typedef struct _KEVENT {
    uint32_t   Lock;
    int32_t    SignalState;
    LIST_ENTRY WaitListHead;
} KEVENT;

typedef struct _IO_REMOVE_LOCK {
    BOOLEAN Removed;
    BOOLEAN Reserved[3];
    int32_t IoCount;
    KEVENT  RemoveEvent;
} IO_REMOVE_LOCK;

typedef struct _IO_STATUS_BLOCK {
    union {
        NTSTATUS Status;
        void    *Pointer;
    };
    uintptr_t Information;
} IO_STATUS_BLOCK;

typedef struct _DRIVER_OBJECT DRIVER_OBJECT;
typedef struct _DEVICE_OBJECT DEVICE_OBJECT;
typedef struct _IRP IRP;
typedef struct _IO_STACK_LOCATION IO_STACK_LOCATION;

typedef NTSTATUS (*PDRIVER_ADD_DEVICE)(DRIVER_OBJECT *DriverObject,
                                       DEVICE_OBJECT *PhysicalDeviceObject);
typedef void     (*PDRIVER_UNLOAD)(DRIVER_OBJECT *DriverObject);
typedef NTSTATUS (*PDRIVER_DISPATCH)(DEVICE_OBJECT *DeviceObject, IRP *Irp);
typedef NTSTATUS (*PIO_COMPLETION_ROUTINE)(DEVICE_OBJECT *DeviceObject,
                                           IRP *Irp, void *Context);

typedef struct _DRIVER_EXTENSION {
    DRIVER_OBJECT     *DriverObject;
    PDRIVER_ADD_DEVICE AddDevice;
    uint32_t           Count;
    UNICODE_STRING     ServiceKeyName;
} DRIVER_EXTENSION;

struct _DRIVER_OBJECT {
    int16_t           Type;
    int16_t           Size;
    DEVICE_OBJECT    *DeviceObject;
    uint32_t          Flags;
    void             *DriverStart;
    uint32_t          DriverSize;
    void             *DriverSection;
    DRIVER_EXTENSION *DriverExtension;
    UNICODE_STRING    DriverName;
    UNICODE_STRING   *HardwareDatabase;
    void             *FastIoDispatch;
    void             *DriverInit;
    void             *DriverStartIo;
    PDRIVER_UNLOAD    DriverUnload;
    PDRIVER_DISPATCH  MajorFunction[IRP_MJ_MAXIMUM_FUNCTION + 1];
};

struct _DEVICE_OBJECT {
    int16_t        Type;
    uint16_t       Size;
    int32_t        ReferenceCount;
    DRIVER_OBJECT *DriverObject;
    DEVICE_OBJECT *NextDevice;
    DEVICE_OBJECT *AttachedDevice;
    IRP           *CurrentIrp;
    void          *Timer;
    uint32_t       Flags;
    uint32_t       Characteristics;
    void          *Vpb;
    void          *DeviceExtension;
    uint32_t       DeviceType;
    CCHAR          StackSize;
};

struct _IO_STACK_LOCATION {
    uint8_t  MajorFunction;
    uint8_t  MinorFunction;
    uint8_t  Flags;
    uint8_t  Control;
    uint64_t Parameters[4];
    DEVICE_OBJECT         *DeviceObject;
    void                  *FileObject;
    PIO_COMPLETION_ROUTINE CompletionRoutine;
    void                  *Context;
};

struct _IRP {
    int16_t         Type;
    uint16_t        Size;
    void           *MdlAddress;
    uint32_t        Flags;
    void           *SystemBuffer;
    LIST_ENTRY      ThreadListEntry;
    IO_STATUS_BLOCK IoStatus;
    CCHAR           RequestorMode;
    BOOLEAN         PendingReturned;
    CCHAR           StackCount;
    CCHAR           CurrentLocation;
    BOOLEAN         Cancel;
    uint8_t         CancelIrql;
    CCHAR           ApcEnvironment;
    uint8_t         AllocationFlags;
    IO_STATUS_BLOCK *UserIosb;
    void           *UserEvent;
    uint64_t        Overlay[2];
    void           *CancelRoutine;
    void           *UserBuffer;
    struct {
        void              *DriverContext[4];
        void              *Thread;
        char              *AuxiliaryBuffer;
        LIST_ENTRY         ListEntry;
        IO_STACK_LOCATION *CurrentStackLocation;
        void              *OriginalFileObject;
    } TailOverlay;
};

_Static_assert(offsetof(DRIVER_OBJECT, DriverExtension) == 0x30, "DRIVER_OBJECT.DriverExtension");
_Static_assert(offsetof(DRIVER_OBJECT, DriverUnload) == 0x68, "DRIVER_OBJECT.DriverUnload");
_Static_assert(offsetof(DRIVER_OBJECT, MajorFunction) == 0x70, "DRIVER_OBJECT.MajorFunction");
_Static_assert(offsetof(DEVICE_OBJECT, Flags) == 0x30, "DEVICE_OBJECT.Flags");
_Static_assert(offsetof(DEVICE_OBJECT, DeviceExtension) == 0x40, "DEVICE_OBJECT.DeviceExtension");
_Static_assert(offsetof(IRP, IoStatus) == 0x30, "IRP.IoStatus");
_Static_assert(offsetof(IRP, TailOverlay.CurrentStackLocation) == 0xB8, "IRP.CurrentStackLocation");
_Static_assert(sizeof(IO_STACK_LOCATION) == 0x48, "sizeof(IO_STACK_LOCATION)");
_Static_assert(sizeof(IO_REMOVE_LOCK) == 0x20, "sizeof(IO_REMOVE_LOCK)");

#pragma dylib(ntoskrnl, "ntoskrnl.exe")
#pragma binding(ntoskrnl::IoCreateDevice, "IoCreateDevice")
#pragma binding(ntoskrnl::IoDeleteDevice, "IoDeleteDevice")
#pragma binding(ntoskrnl::IoAttachDeviceToDeviceStack, "IoAttachDeviceToDeviceStack")
#pragma binding(ntoskrnl::IoDetachDevice, "IoDetachDevice")
#pragma binding(ntoskrnl::IoRegisterDeviceInterface, "IoRegisterDeviceInterface")
#pragma binding(ntoskrnl::IoSetDeviceInterfaceState, "IoSetDeviceInterfaceState")
#pragma binding(ntoskrnl::IoInitializeRemoveLockEx, "IoInitializeRemoveLockEx")
#pragma binding(ntoskrnl::IoAcquireRemoveLockEx, "IoAcquireRemoveLockEx")
#pragma binding(ntoskrnl::IoReleaseRemoveLockEx, "IoReleaseRemoveLockEx")
#pragma binding(ntoskrnl::IoReleaseRemoveLockAndWaitEx, "IoReleaseRemoveLockAndWaitEx")
#pragma binding(ntoskrnl::IofCallDriver, "IofCallDriver")
#pragma binding(ntoskrnl::IofCompleteRequest, "IofCompleteRequest")
#pragma binding(ntoskrnl::PoStartNextPowerIrp, "PoStartNextPowerIrp")
#pragma binding(ntoskrnl::PoCallDriver, "PoCallDriver")
#pragma binding(ntoskrnl::KeInitializeEvent, "KeInitializeEvent")
#pragma binding(ntoskrnl::KeSetEvent, "KeSetEvent")
#pragma binding(ntoskrnl::KeWaitForSingleObject, "KeWaitForSingleObject")
#pragma binding(ntoskrnl::RtlFreeUnicodeString, "RtlFreeUnicodeString")
#pragma binding(ntoskrnl::DbgPrintEx, "DbgPrintEx")

NTSTATUS IoCreateDevice(DRIVER_OBJECT *DriverObject, uint32_t DeviceExtensionSize,
                        UNICODE_STRING *DeviceName, uint32_t DeviceType,
                        uint32_t DeviceCharacteristics, BOOLEAN Exclusive,
                        DEVICE_OBJECT **DeviceObject);
void     IoDeleteDevice(DEVICE_OBJECT *DeviceObject);
DEVICE_OBJECT *IoAttachDeviceToDeviceStack(DEVICE_OBJECT *SourceDevice,
                                           DEVICE_OBJECT *TargetDevice);
void     IoDetachDevice(DEVICE_OBJECT *TargetDevice);
NTSTATUS IoRegisterDeviceInterface(DEVICE_OBJECT *PhysicalDeviceObject,
                                   const GUID *InterfaceClassGuid,
                                   UNICODE_STRING *ReferenceString,
                                   UNICODE_STRING *SymbolicLinkName);
NTSTATUS IoSetDeviceInterfaceState(UNICODE_STRING *SymbolicLinkName, BOOLEAN Enable);
void     IoInitializeRemoveLockEx(IO_REMOVE_LOCK *Lock, uint32_t AllocateTag,
                                  uint32_t MaxLockedMinutes, uint32_t HighWatermark,
                                  uint32_t RemlockSize);
NTSTATUS IoAcquireRemoveLockEx(IO_REMOVE_LOCK *RemoveLock, void *Tag,
                               const char *File, uint32_t Line, uint32_t RemlockSize);
void     IoReleaseRemoveLockEx(IO_REMOVE_LOCK *RemoveLock, void *Tag, uint32_t RemlockSize);
void     IoReleaseRemoveLockAndWaitEx(IO_REMOVE_LOCK *RemoveLock, void *Tag, uint32_t RemlockSize);
NTSTATUS IofCallDriver(DEVICE_OBJECT *DeviceObject, IRP *Irp);
void     IofCompleteRequest(IRP *Irp, CCHAR PriorityBoost);
void     PoStartNextPowerIrp(IRP *Irp);
NTSTATUS PoCallDriver(DEVICE_OBJECT *DeviceObject, IRP *Irp);
void     KeInitializeEvent(KEVENT *Event, int32_t Type, BOOLEAN State);
int32_t  KeSetEvent(KEVENT *Event, int32_t Increment, BOOLEAN Wait);
NTSTATUS KeWaitForSingleObject(void *Object, int32_t WaitReason, CCHAR WaitMode,
                               BOOLEAN Alertable, int64_t *Timeout);
void     RtlFreeUnicodeString(UNICODE_STRING *UnicodeString);
uint32_t DbgPrintEx(uint32_t ComponentId, uint32_t Level, const char *Format, ...);

/* {A64F2C81-7E4B-4D19-9A5E-31C8D2B05F10} */
static const GUID GUID_DEVINTERFACE_BADC_PNP = {
    0xA64F2C81u, 0x7E4Bu, 0x4D19u,
    { 0x9Au, 0x5Eu, 0x31u, 0xC8u, 0xD2u, 0xB0u, 0x5Fu, 0x10u }
};

typedef enum {
    PNP_STATE_STOPPED = 0,
    PNP_STATE_STARTED,
    PNP_STATE_STOP_PENDING,
    PNP_STATE_REMOVE_PENDING,
    PNP_STATE_SURPRISE_REMOVED,
    PNP_STATE_REMOVED
} PNP_DEVICE_STATE;

typedef struct _PNP_DEVICE_EXT {
    DEVICE_OBJECT   *Self;
    DEVICE_OBJECT   *Pdo;
    DEVICE_OBJECT   *LowerDevice;
    PNP_DEVICE_STATE State;
    PNP_DEVICE_STATE PrevState;
    BOOLEAN          InterfaceRegistered;
    UNICODE_STRING   InterfaceName;
    IO_REMOVE_LOCK   RemoveLock;
} PNP_DEVICE_EXT;

static void kmem_zero(void *dst, size_t n) {
    uint8_t *p = (uint8_t *)dst;
    for (size_t i = 0; i < n; i++) p[i] = 0;
}

static IO_STACK_LOCATION *io_current_sp(IRP *irp) {
    return irp->TailOverlay.CurrentStackLocation;
}

static void io_skip_current_sp(IRP *irp) {
    irp->CurrentLocation++;
    irp->TailOverlay.CurrentStackLocation++;
}

static void io_copy_current_sp_to_next(IRP *irp) {
    IO_STACK_LOCATION *cur = irp->TailOverlay.CurrentStackLocation;
    IO_STACK_LOCATION *next = cur - 1;
    const uint8_t *src = (const uint8_t *)cur;
    uint8_t *dst = (uint8_t *)next;
    for (size_t i = 0; i < offsetof(IO_STACK_LOCATION, CompletionRoutine); i++) {
        dst[i] = src[i];
    }
    next->Control = 0;
}

static void io_set_completion(IRP *irp, PIO_COMPLETION_ROUTINE fn, void *ctx) {
    IO_STACK_LOCATION *next = irp->TailOverlay.CurrentStackLocation - 1;
    next->CompletionRoutine = fn;
    next->Context = ctx;
    next->Control = SL_INVOKE_ON_SUCCESS | SL_INVOKE_ON_ERROR | SL_INVOKE_ON_CANCEL;
}

static NTSTATUS PnpSyncCompletion(DEVICE_OBJECT *DeviceObject, IRP *Irp, void *Context) {
    (void)DeviceObject;
    DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_TRACE_LEVEL,
               "badc-pnp: lower driver completed IRP=%p status=0x%08X\n",
               Irp, (unsigned int)Irp->IoStatus.Status);
    KeSetEvent((KEVENT *)Context, IO_NO_INCREMENT, 0);
    return STATUS_MORE_PROCESSING_REQUIRED;
}

static NTSTATUS PnpForwardSync(PNP_DEVICE_EXT *ext, IRP *irp) {
    KEVENT event;
    KeInitializeEvent(&event, NotificationEvent, 0);
    io_copy_current_sp_to_next(irp);
    io_set_completion(irp, PnpSyncCompletion, &event);
    NTSTATUS st = IofCallDriver(ext->LowerDevice, irp);
    if (st == STATUS_PENDING) {
        DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_TRACE_LEVEL,
                   "badc-pnp: waiting for pending lower IRP=%p\n", irp);
        KeWaitForSingleObject(&event, Executive, KernelMode, 0, NULL);
        st = irp->IoStatus.Status;
    }
    return st;
}

static NTSTATUS PnpCreateClose(DEVICE_OBJECT *DeviceObject, IRP *Irp) {
    PNP_DEVICE_EXT *ext = (PNP_DEVICE_EXT *)DeviceObject->DeviceExtension;
    IO_STACK_LOCATION *sp = io_current_sp(Irp);
    NTSTATUS st = (ext->State == PNP_STATE_STARTED) ? STATUS_SUCCESS : STATUS_DELETE_PENDING;
    DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_INFO_LEVEL,
               "badc-pnp: %s FDO=%p state=%d -> status=0x%08X\n",
               (sp->MajorFunction == IRP_MJ_CREATE) ? "IRP_MJ_CREATE" : "IRP_MJ_CLOSE",
               DeviceObject, (int)ext->State, (unsigned int)st);
    Irp->IoStatus.Status = st;
    Irp->IoStatus.Information = 0;
    IofCompleteRequest(Irp, IO_NO_INCREMENT);
    return st;
}

static NTSTATUS PnpDispatch(DEVICE_OBJECT *DeviceObject, IRP *Irp) {
    PNP_DEVICE_EXT *ext = (PNP_DEVICE_EXT *)DeviceObject->DeviceExtension;
    IO_STACK_LOCATION *sp = io_current_sp(Irp);
    uint8_t minor = sp->MinorFunction;
    NTSTATUS st = IoAcquireRemoveLockEx(&ext->RemoveLock, Irp, __FILE__, __LINE__,
                                        (uint32_t)sizeof(IO_REMOVE_LOCK));
    if (!NT_SUCCESS(st)) {
        DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_WARNING_LEVEL,
                   "badc-pnp: minor=0x%02X rejected (remove lock status=0x%08X)\n",
                   (unsigned int)minor, (unsigned int)st);
        Irp->IoStatus.Status = st;
        IofCompleteRequest(Irp, IO_NO_INCREMENT);
        return st;
    }

    BOOLEAN lockHeld = 1;
    __try {
        switch (minor) {
        case IRP_MN_START_DEVICE:
            DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_INFO_LEVEL,
                       "badc-pnp: IRP_MN_START_DEVICE (FDO=%p)\n", DeviceObject);
            st = PnpForwardSync(ext, Irp);
            if (NT_SUCCESS(st)) {
                ext->State = PNP_STATE_STARTED;
                if (ext->InterfaceRegistered) {
                    NTSTATUS ifSt = IoSetDeviceInterfaceState(&ext->InterfaceName, 1);
                    DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_INFO_LEVEL,
                               "badc-pnp: enable interface %wZ -> 0x%08X\n",
                               &ext->InterfaceName, (unsigned int)ifSt);
                }
                DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_INFO_LEVEL,
                           "badc-pnp: device started (FDO=%p)\n", DeviceObject);
            } else {
                DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_ERROR_LEVEL,
                           "badc-pnp: lower START_DEVICE failed (status=0x%08X)\n",
                           (unsigned int)st);
            }
            Irp->IoStatus.Status = st;
            IofCompleteRequest(Irp, IO_NO_INCREMENT);
            __leave;

        case IRP_MN_QUERY_STOP_DEVICE:
            DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_INFO_LEVEL, "badc-pnp: IRP_MN_QUERY_STOP_DEVICE\n");
            ext->PrevState = ext->State;
            ext->State = PNP_STATE_STOP_PENDING;
            Irp->IoStatus.Status = STATUS_SUCCESS;
            break;

        case IRP_MN_CANCEL_STOP_DEVICE:
            DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_INFO_LEVEL, "badc-pnp: IRP_MN_CANCEL_STOP_DEVICE\n");
            if (ext->State == PNP_STATE_STOP_PENDING) ext->State = ext->PrevState;
            Irp->IoStatus.Status = STATUS_SUCCESS;
            break;

        case IRP_MN_STOP_DEVICE:
            DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_INFO_LEVEL, "badc-pnp: IRP_MN_STOP_DEVICE\n");
            if (ext->InterfaceRegistered) IoSetDeviceInterfaceState(&ext->InterfaceName, 0);
            ext->State = PNP_STATE_STOPPED;
            Irp->IoStatus.Status = STATUS_SUCCESS;
            break;

        case IRP_MN_QUERY_REMOVE_DEVICE:
            DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_INFO_LEVEL, "badc-pnp: IRP_MN_QUERY_REMOVE_DEVICE\n");
            ext->PrevState = ext->State;
            ext->State = PNP_STATE_REMOVE_PENDING;
            Irp->IoStatus.Status = STATUS_SUCCESS;
            break;

        case IRP_MN_CANCEL_REMOVE_DEVICE:
            DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_INFO_LEVEL, "badc-pnp: IRP_MN_CANCEL_REMOVE_DEVICE\n");
            if (ext->State == PNP_STATE_REMOVE_PENDING) ext->State = ext->PrevState;
            Irp->IoStatus.Status = STATUS_SUCCESS;
            break;

        case IRP_MN_SURPRISE_REMOVAL:
            DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_WARNING_LEVEL, "badc-pnp: IRP_MN_SURPRISE_REMOVAL\n");
            if (ext->InterfaceRegistered) IoSetDeviceInterfaceState(&ext->InterfaceName, 0);
            ext->State = PNP_STATE_SURPRISE_REMOVED;
            Irp->IoStatus.Status = STATUS_SUCCESS;
            break;

        case IRP_MN_REMOVE_DEVICE:
            DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_INFO_LEVEL,
                       "badc-pnp: IRP_MN_REMOVE_DEVICE draining I/O (FDO=%p)\n", DeviceObject);
            if (ext->InterfaceRegistered) {
                IoSetDeviceInterfaceState(&ext->InterfaceName, 0);
                RtlFreeUnicodeString(&ext->InterfaceName);
                ext->InterfaceRegistered = 0;
            }
            ext->State = PNP_STATE_REMOVED;
            /* Consume remove lock and drain all active I/O before deleting the FDO. */
            lockHeld = 0;
            IoReleaseRemoveLockAndWaitEx(&ext->RemoveLock, Irp, (uint32_t)sizeof(IO_REMOVE_LOCK));
            Irp->IoStatus.Status = STATUS_SUCCESS;
            io_skip_current_sp(Irp);
            st = IofCallDriver(ext->LowerDevice, Irp);
            IoDetachDevice(ext->LowerDevice);
            IoDeleteDevice(DeviceObject);
            DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_INFO_LEVEL,
                       "badc-pnp: FDO=%p detached and deleted (status=0x%08X)\n",
                       DeviceObject, (unsigned int)st);
            __leave;

        default:
            DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_TRACE_LEVEL,
                       "badc-pnp: forwarding unhandled PnP minor=0x%02X\n",
                       (unsigned int)minor);
            break;
        }

        io_skip_current_sp(Irp);
        st = IofCallDriver(ext->LowerDevice, Irp);
    } __finally {
        if (lockHeld) {
            IoReleaseRemoveLockEx(&ext->RemoveLock, Irp, (uint32_t)sizeof(IO_REMOVE_LOCK));
        }
        if (AbnormalTermination()) {
            DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_ERROR_LEVEL,
                       "badc-pnp: abnormal unwind in PnpDispatch minor=0x%02X\n",
                       (unsigned int)minor);
        }
    }
    return st;
}

static NTSTATUS PowerDispatch(DEVICE_OBJECT *DeviceObject, IRP *Irp) {
    PNP_DEVICE_EXT *ext = (PNP_DEVICE_EXT *)DeviceObject->DeviceExtension;
    IO_STACK_LOCATION *sp = io_current_sp(Irp);
    DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_TRACE_LEVEL,
               "badc-pnp: IRP_MJ_POWER minor=0x%02X FDO=%p\n",
               (unsigned int)sp->MinorFunction, DeviceObject);
    PoStartNextPowerIrp(Irp);
    io_skip_current_sp(Irp);
    return PoCallDriver(ext->LowerDevice, Irp);
}

static NTSTATUS SystemControlDispatch(DEVICE_OBJECT *DeviceObject, IRP *Irp) {
    PNP_DEVICE_EXT *ext = (PNP_DEVICE_EXT *)DeviceObject->DeviceExtension;
    DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_TRACE_LEVEL,
               "badc-pnp: forwarding IRP_MJ_SYSTEM_CONTROL FDO=%p\n", DeviceObject);
    io_skip_current_sp(Irp);
    return IofCallDriver(ext->LowerDevice, Irp);
}

static NTSTATUS PnpAddDevice(DRIVER_OBJECT *DriverObject, DEVICE_OBJECT *PhysicalDeviceObject) {
    DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_INFO_LEVEL,
               "badc-pnp: AddDevice entered (PDO=%p)\n", PhysicalDeviceObject);
    DEVICE_OBJECT *fdo = NULL;
    NTSTATUS st = IoCreateDevice(DriverObject, (uint32_t)sizeof(PNP_DEVICE_EXT), NULL,
                                 FILE_DEVICE_UNKNOWN, FILE_DEVICE_SECURE_OPEN, 0, &fdo);
    if (!NT_SUCCESS(st)) {
        DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_ERROR_LEVEL,
                   "badc-pnp: IoCreateDevice failed (status=0x%08X)\n", (unsigned int)st);
        return st;
    }

    PNP_DEVICE_EXT *ext = (PNP_DEVICE_EXT *)fdo->DeviceExtension;
    kmem_zero(ext, sizeof(*ext));
    ext->Self = fdo;
    ext->Pdo = PhysicalDeviceObject;
    ext->State = PNP_STATE_STOPPED;
    IoInitializeRemoveLockEx(&ext->RemoveLock, 0x506E5042u /* 'BPnP' */, 0, 0,
                             (uint32_t)sizeof(IO_REMOVE_LOCK));

    ext->LowerDevice = IoAttachDeviceToDeviceStack(fdo, PhysicalDeviceObject);
    if (!ext->LowerDevice) {
        DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_ERROR_LEVEL,
                   "badc-pnp: IoAttachDeviceToDeviceStack failed for PDO=%p\n",
                   PhysicalDeviceObject);
        IoDeleteDevice(fdo);
        return STATUS_NO_SUCH_DEVICE;
    }

    st = IoRegisterDeviceInterface(PhysicalDeviceObject, &GUID_DEVINTERFACE_BADC_PNP,
                                   NULL, &ext->InterfaceName);
    if (NT_SUCCESS(st)) {
        ext->InterfaceRegistered = 1;
        DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_INFO_LEVEL,
                   "badc-pnp: registered device interface %wZ\n", &ext->InterfaceName);
    } else {
        DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_WARNING_LEVEL,
                   "badc-pnp: IoRegisterDeviceInterface failed (status=0x%08X)\n",
                   (unsigned int)st);
    }

    fdo->Flags |= DO_BUFFERED_IO | (ext->LowerDevice->Flags & DO_POWER_PAGABLE);
    fdo->Flags &= ~DO_DEVICE_INITIALIZING;

    DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_INFO_LEVEL,
               "badc-pnp: AddDevice complete FDO=%p -> Lower=%p\n", fdo, ext->LowerDevice);
    return STATUS_SUCCESS;
}

static void PnpUnload(DRIVER_OBJECT *DriverObject) {
    DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_INFO_LEVEL,
               "badc-pnp: DriverUnload (drv=%p)\n", DriverObject);
}

NTSTATUS DriverEntry(DRIVER_OBJECT *DriverObject, UNICODE_STRING *RegistryPath) {
    DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_INFO_LEVEL,
               "badc-pnp: DriverEntry (drv=%p reg=%wZ)\n", DriverObject, RegistryPath);
    DriverObject->DriverUnload = PnpUnload;
    DriverObject->DriverExtension->AddDevice = PnpAddDevice;
    DriverObject->MajorFunction[IRP_MJ_CREATE] = PnpCreateClose;
    DriverObject->MajorFunction[IRP_MJ_CLOSE] = PnpCreateClose;
    DriverObject->MajorFunction[IRP_MJ_PNP] = PnpDispatch;
    DriverObject->MajorFunction[IRP_MJ_POWER] = PowerDispatch;
    DriverObject->MajorFunction[IRP_MJ_SYSTEM_CONTROL] = SystemControlDispatch;
    DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_INFO_LEVEL, "badc-pnp: DriverEntry ready\n");
    return STATUS_SUCCESS;
}
