/* Windows WDM IOCTL Device Driver (.sys).
 *
 * Pair this driver with the "IOCTL Control Program (.exe)" example under
 * Windows -> Drivers. Both share `ioctl_shared.h`:
 *   - Creates device `\Device\BadcIoctl` (DO_BUFFERED_IO) and Win32 symlink
 *     `\DosDevices\BadcIoctl` (`\\.\BadcIoctl`)
 *   - Handles IRP_MJ_CREATE, IRP_MJ_CLOSE, and IRP_MJ_DEVICE_CONTROL
 *   - Uses SEH (__try/__finally + __try/__except with GetExceptionCode()) to
 *     guard IOCTL payload access and guarantee IRP completion on every path
 *   - Emits verbose DbgPrintEx diagnostics for every open, close, IOCTL, and
 *     validation/exception path. */

#pragma subsystem(driver)
#pragma entrypoint(DriverEntry)

#include <excpt.h>
#include <stddef.h>
#include <stdint.h>
#include "ioctl_shared.h"

typedef int32_t NTSTATUS;
typedef uint8_t BOOLEAN;
typedef int8_t CCHAR;
typedef uint16_t WCHAR;

#define STATUS_SUCCESS                ((NTSTATUS)0x00000000L)
#define STATUS_INVALID_PARAMETER      ((NTSTATUS)0xC000000DL)
#define STATUS_INVALID_DEVICE_REQUEST ((NTSTATUS)0xC0000010L)
#define STATUS_BUFFER_TOO_SMALL       ((NTSTATUS)0xC0000023L)
#define NT_SUCCESS(s)                 ((NTSTATUS)(s) >= 0)

#define FILE_DEVICE_SECURE_OPEN       0x00000100u
#define DO_BUFFERED_IO                0x00000004u
#define DO_DEVICE_INITIALIZING        0x00000080u

#define IRP_MJ_CREATE                 0x00u
#define IRP_MJ_CLOSE                  0x02u
#define IRP_MJ_DEVICE_CONTROL         0x0Eu
#define IRP_MJ_MAXIMUM_FUNCTION       0x1Bu

#define IO_NO_INCREMENT               ((CCHAR)0)
#define DPFLTR_IHVDRIVER_ID           77u
#define DPFLTR_ERROR_LEVEL            0u
#define DPFLTR_WARNING_LEVEL          1u
#define DPFLTR_TRACE_LEVEL            2u
#define DPFLTR_INFO_LEVEL             3u

typedef struct _UNICODE_STRING {
    uint16_t Length;
    uint16_t MaximumLength;
    WCHAR   *Buffer;
} UNICODE_STRING;

typedef struct _LIST_ENTRY {
    struct _LIST_ENTRY *Flink;
    struct _LIST_ENTRY *Blink;
} LIST_ENTRY;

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

typedef void     (*PDRIVER_UNLOAD)(DRIVER_OBJECT *DriverObject);
typedef NTSTATUS (*PDRIVER_DISPATCH)(DEVICE_OBJECT *DeviceObject, IRP *Irp);

struct _DRIVER_OBJECT {
    int16_t          Type;
    int16_t          Size;
    DEVICE_OBJECT   *DeviceObject;
    uint32_t         Flags;
    void            *DriverStart;
    uint32_t         DriverSize;
    void            *DriverSection;
    void            *DriverExtension;
    UNICODE_STRING   DriverName;
    UNICODE_STRING  *HardwareDatabase;
    void            *FastIoDispatch;
    void            *DriverInit;
    void            *DriverStartIo;
    PDRIVER_UNLOAD   DriverUnload;
    PDRIVER_DISPATCH MajorFunction[IRP_MJ_MAXIMUM_FUNCTION + 1];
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

/* On 64-bit Windows, IO_STACK_LOCATION.Parameters.DeviceIoControl aligns each
 * ULONG to POINTER_ALIGNMENT (8 bytes). */
typedef struct _IO_STACK_LOCATION {
    uint8_t MajorFunction;
    uint8_t MinorFunction;
    uint8_t Flags;
    uint8_t Control;
    uint32_t _pad0;
    struct {
        uint32_t OutputBufferLength;
        uint32_t _pad1;
        uint32_t InputBufferLength;
        uint32_t _pad2;
        uint32_t IoControlCode;
        uint32_t _pad3;
        void    *Type3InputBuffer;
    } DeviceIoControl;
    DEVICE_OBJECT *DeviceObject;
    void          *FileObject;
    void          *CompletionRoutine;
    void          *Context;
} IO_STACK_LOCATION;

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

_Static_assert(offsetof(DRIVER_OBJECT, MajorFunction) == 0x70, "DRIVER_OBJECT.MajorFunction");
_Static_assert(offsetof(IRP, SystemBuffer) == 0x18, "IRP.SystemBuffer");
_Static_assert(offsetof(IRP, IoStatus) == 0x30, "IRP.IoStatus");
_Static_assert(offsetof(IRP, TailOverlay.CurrentStackLocation) == 0xB8, "IRP.CurrentStackLocation");
_Static_assert(offsetof(IO_STACK_LOCATION, DeviceIoControl.InputBufferLength) == 0x10, "InputBufferLength");
_Static_assert(offsetof(IO_STACK_LOCATION, DeviceIoControl.IoControlCode) == 0x18, "IoControlCode");
_Static_assert(sizeof(IO_STACK_LOCATION) == 0x48, "sizeof(IO_STACK_LOCATION)");

#pragma dylib(ntoskrnl, "ntoskrnl.exe")
#pragma binding(ntoskrnl::IoCreateDevice, "IoCreateDevice")
#pragma binding(ntoskrnl::IoDeleteDevice, "IoDeleteDevice")
#pragma binding(ntoskrnl::IoCreateSymbolicLink, "IoCreateSymbolicLink")
#pragma binding(ntoskrnl::IoDeleteSymbolicLink, "IoDeleteSymbolicLink")
#pragma binding(ntoskrnl::IofCompleteRequest, "IofCompleteRequest")
#pragma binding(ntoskrnl::RtlInitUnicodeString, "RtlInitUnicodeString")
#pragma binding(ntoskrnl::DbgPrintEx, "DbgPrintEx")

NTSTATUS IoCreateDevice(DRIVER_OBJECT *DriverObject, uint32_t DeviceExtensionSize,
                        UNICODE_STRING *DeviceName, uint32_t DeviceType,
                        uint32_t DeviceCharacteristics, BOOLEAN Exclusive,
                        DEVICE_OBJECT **DeviceObject);
void     IoDeleteDevice(DEVICE_OBJECT *DeviceObject);
NTSTATUS IoCreateSymbolicLink(UNICODE_STRING *SymbolicLinkName, UNICODE_STRING *DeviceName);
NTSTATUS IoDeleteSymbolicLink(UNICODE_STRING *SymbolicLinkName);
void     IofCompleteRequest(IRP *Irp, CCHAR PriorityBoost);
void     RtlInitUnicodeString(UNICODE_STRING *DestinationString, const WCHAR *SourceString);
uint32_t DbgPrintEx(uint32_t ComponentId, uint32_t Level, const char *Format, ...);

static volatile uint64_t g_IoctlCount = 0;
static volatile uint64_t g_BytesTransformed = 0;
static volatile uint32_t g_Sequence = 0;
static volatile uint32_t g_OpenHandles = 0;

static NTSTATUS IoctlCreateClose(DEVICE_OBJECT *DeviceObject, IRP *Irp) {
    (void)DeviceObject;
    IO_STACK_LOCATION *sp = Irp->TailOverlay.CurrentStackLocation;
    if (sp->MajorFunction == IRP_MJ_CREATE) {
        g_OpenHandles++;
        DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_INFO_LEVEL,
                   "badc-ioctl: handle opened (open=%u)\n", (unsigned int)g_OpenHandles);
    } else {
        if (g_OpenHandles > 0) g_OpenHandles--;
        DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_INFO_LEVEL,
                   "badc-ioctl: handle closed (open=%u)\n", (unsigned int)g_OpenHandles);
    }
    Irp->IoStatus.Status = STATUS_SUCCESS;
    Irp->IoStatus.Information = 0;
    IofCompleteRequest(Irp, IO_NO_INCREMENT);
    return STATUS_SUCCESS;
}

static NTSTATUS IoctlDispatch(DEVICE_OBJECT *DeviceObject, IRP *Irp) {
    (void)DeviceObject;
    IO_STACK_LOCATION *sp = Irp->TailOverlay.CurrentStackLocation;
    uint32_t code = sp->DeviceIoControl.IoControlCode;
    uint32_t inLen = sp->DeviceIoControl.InputBufferLength;
    uint32_t outLen = sp->DeviceIoControl.OutputBufferLength;
    void *buf = Irp->SystemBuffer;

    NTSTATUS status = STATUS_SUCCESS;
    uintptr_t info = 0;

    DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_TRACE_LEVEL,
               "badc-ioctl: IRP_MJ_DEVICE_CONTROL code=0x%08X inLen=%u outLen=%u\n",
               code, inLen, outLen);

    __try {
        __try {
            switch (code) {
            case IOCTL_BADC_GET_INFO:
                if (!buf || outLen < sizeof(BADC_DRIVER_INFO)) {
                    DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_WARNING_LEVEL,
                               "badc-ioctl: GET_INFO buffer too small (%u < %zu)\n",
                               outLen, sizeof(BADC_DRIVER_INFO));
                    status = STATUS_BUFFER_TOO_SMALL;
                    __leave;
                }
                {
                    BADC_DRIVER_INFO *out = (BADC_DRIVER_INFO *)buf;
                    out->version = BADC_DRIVER_VERSION;
                    out->reserved = 0;
                    out->ioctl_count = g_IoctlCount;
                    out->bytes_transformed = g_BytesTransformed;
                    info = sizeof(BADC_DRIVER_INFO);
                    DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_INFO_LEVEL,
                               "badc-ioctl: GET_INFO -> ioctls=%llu bytes=%llu\n",
                               (unsigned long long)out->ioctl_count,
                               (unsigned long long)out->bytes_transformed);
                }
                break;

            case IOCTL_BADC_ECHO_XOR:
                if (!buf || inLen < sizeof(BADC_ECHO_REQUEST) ||
                    outLen < sizeof(BADC_ECHO_RESPONSE)) {
                    DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_WARNING_LEVEL,
                               "badc-ioctl: ECHO_XOR buffer too small (in=%u out=%u)\n",
                               inLen, outLen);
                    status = STATUS_BUFFER_TOO_SMALL;
                    __leave;
                }
                {
                    /* Copy request out of SystemBuffer first since METHOD_BUFFERED aliases
                     * the input and output buffer in the same kernel allocation. */
                    BADC_ECHO_REQUEST req = *(const BADC_ECHO_REQUEST *)buf;
                    if (req.length > BADC_MAX_PAYLOAD) {
                        DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_WARNING_LEVEL,
                                   "badc-ioctl: ECHO_XOR invalid length %u > %u\n",
                                   req.length, BADC_MAX_PAYLOAD);
                        status = STATUS_INVALID_PARAMETER;
                        __leave;
                    }
                    BADC_ECHO_RESPONSE *resp = (BADC_ECHO_RESPONSE *)buf;
                    resp->length = req.length;
                    resp->sequence = ++g_Sequence;
                    for (uint32_t i = 0; i < req.length; i++) {
                        resp->data[i] = (uint8_t)(req.data[i] ^ req.key);
                    }
                    for (uint32_t i = req.length; i < BADC_MAX_PAYLOAD; i++) {
                        resp->data[i] = 0;
                    }
                    g_IoctlCount++;
                    g_BytesTransformed += req.length;
                    info = sizeof(BADC_ECHO_RESPONSE);
                    DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_INFO_LEVEL,
                               "badc-ioctl: ECHO_XOR seq=%u key=0x%02X len=%u\n",
                               resp->sequence, (unsigned int)req.key, req.length);
                }
                break;

            case IOCTL_BADC_RESET_STATS:
                g_IoctlCount = 0;
                g_BytesTransformed = 0;
                g_Sequence = 0;
                info = 0;
                DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_INFO_LEVEL,
                           "badc-ioctl: RESET_STATS cleared counters\n");
                break;

            default:
                DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_WARNING_LEVEL,
                           "badc-ioctl: unknown IOCTL code=0x%08X\n", code);
                status = STATUS_INVALID_DEVICE_REQUEST;
                break;
            }
        } __except (EXCEPTION_EXECUTE_HANDLER) {
            status = (NTSTATUS)GetExceptionCode();
            info = 0;
            DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_ERROR_LEVEL,
                       "badc-ioctl: caught exception 0x%08X handling code=0x%08X\n",
                       (unsigned int)status, code);
        }
    } __finally {
        Irp->IoStatus.Status = status;
        Irp->IoStatus.Information = info;
        IofCompleteRequest(Irp, IO_NO_INCREMENT);
    }
    return status;
}

static void IoctlUnload(DRIVER_OBJECT *DriverObject) {
    UNICODE_STRING symLink;
    RtlInitUnicodeString(&symLink, BADC_DOS_SYMLINK_NAME);
    NTSTATUS st = IoDeleteSymbolicLink(&symLink);
    if (DriverObject->DeviceObject) {
        IoDeleteDevice(DriverObject->DeviceObject);
    }
    DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_INFO_LEVEL,
               "badc-ioctl: unloaded (unlink=0x%08X ioctls=%llu bytes=%llu)\n",
               (unsigned int)st,
               (unsigned long long)g_IoctlCount,
               (unsigned long long)g_BytesTransformed);
}

NTSTATUS DriverEntry(DRIVER_OBJECT *DriverObject, UNICODE_STRING *RegistryPath) {
    DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_INFO_LEVEL,
               "badc-ioctl: DriverEntry (drv=%p reg=%wZ)\n", DriverObject, RegistryPath);
    UNICODE_STRING devName, symLink;
    RtlInitUnicodeString(&devName, BADC_NT_DEVICE_NAME);
    RtlInitUnicodeString(&symLink, BADC_DOS_SYMLINK_NAME);

    DEVICE_OBJECT *device = NULL;
    NTSTATUS st = IoCreateDevice(DriverObject, 0, &devName, BADC_DEVICE_TYPE,
                                 FILE_DEVICE_SECURE_OPEN, 0, &device);
    if (!NT_SUCCESS(st)) {
        DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_ERROR_LEVEL,
                   "badc-ioctl: IoCreateDevice(%wZ) failed (status=0x%08X)\n",
                   &devName, (unsigned int)st);
        return st;
    }

    st = IoCreateSymbolicLink(&symLink, &devName);
    if (!NT_SUCCESS(st)) {
        DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_ERROR_LEVEL,
                   "badc-ioctl: IoCreateSymbolicLink(%wZ) failed (status=0x%08X)\n",
                   &symLink, (unsigned int)st);
        IoDeleteDevice(device);
        return st;
    }

    DriverObject->DriverUnload = IoctlUnload;
    DriverObject->MajorFunction[IRP_MJ_CREATE] = IoctlCreateClose;
    DriverObject->MajorFunction[IRP_MJ_CLOSE] = IoctlCreateClose;
    DriverObject->MajorFunction[IRP_MJ_DEVICE_CONTROL] = IoctlDispatch;

    device->Flags |= DO_BUFFERED_IO;
    device->Flags &= ~DO_DEVICE_INITIALIZING;

    DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_INFO_LEVEL,
               "badc-ioctl: ready (%wZ -> %wZ)\n", &symLink, &devName);
    return STATUS_SUCCESS;
}
