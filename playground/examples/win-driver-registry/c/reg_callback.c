/* Windows Registry Callback / Filter Driver (.sys).
 *
 * Hooks Windows Registry operations through Configuration Manager (Cm) with
 * SEH guards and verbose DbgPrintEx tracing:
 *   - DriverEntry registers `RegistryCallback` with CmRegisterCallbackEx at
 *     altitude `360000`
 *   - Intercepts RegNtPreCreateKeyEx, RegNtPreOpenKeyEx, RegNtPreSetValueKey,
 *     RegNtPreDeleteValueKey, and RegNtPreDeleteKey
 *   - Uses __try/__finally around CmCallbackGetKeyObjectIDEx so the key name
 *     reference is always released by CmCallbackReleaseKeyObjectIDEx
 *   - Uses __try/__except (EXCEPTION_EXECUTE_HANDLER) when reading caller-
 *     supplied ValueName / CompleteName / Data fields
 *   - Demonstrates active policy enforcement by denying writes or deletes to
 *     a guarded value name (`BadcProtected`) with STATUS_ACCESS_DENIED.
 *
 * Imports resolve directly against ntoskrnl.exe. */

#pragma subsystem(driver)
#pragma entrypoint(DriverEntry)

#include <excpt.h>
#include <stddef.h>
#include <stdint.h>

typedef int32_t NTSTATUS;
typedef uint16_t WCHAR;

#define STATUS_SUCCESS         ((NTSTATUS)0x00000000L)
#define STATUS_ACCESS_DENIED   ((NTSTATUS)0xC0000022L)
#define NT_SUCCESS(s)          ((NTSTATUS)(s) >= 0)

/* REG_NOTIFY_CLASS values (wdm.h). */
#define RegNtPreDeleteKey      0u
#define RegNtPreSetValueKey    1u
#define RegNtPreDeleteValueKey 2u
#define RegNtPreCreateKeyEx    26u
#define RegNtPreOpenKeyEx      27u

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

typedef struct _DRIVER_OBJECT DRIVER_OBJECT;
typedef void (*PDRIVER_UNLOAD)(DRIVER_OBJECT *DriverObject);

struct _DRIVER_OBJECT {
    char           _header_pad[0x68];
    PDRIVER_UNLOAD DriverUnload;
};

typedef struct _REG_DELETE_KEY_INFORMATION {
    void *Object;
    void *CallContext;
    void *ObjectContext;
    void *Reserved;
} REG_DELETE_KEY_INFORMATION;

typedef struct _REG_SET_VALUE_KEY_INFORMATION {
    void           *Object;
    UNICODE_STRING *ValueName;
    uint32_t        TitleIndex;
    uint32_t        Type;
    void           *Data;
    uint32_t        DataSize;
    void           *CallContext;
    void           *ObjectContext;
    void           *Reserved;
} REG_SET_VALUE_KEY_INFORMATION;

typedef struct _REG_DELETE_VALUE_KEY_INFORMATION {
    void           *Object;
    UNICODE_STRING *ValueName;
    void           *CallContext;
    void           *ObjectContext;
    void           *Reserved;
} REG_DELETE_VALUE_KEY_INFORMATION;

typedef struct _REG_CREATE_KEY_INFORMATION {
    UNICODE_STRING *CompleteName;
    void           *RootObject;
    void           *ObjectType;
    uint32_t        Options;
    UNICODE_STRING *Class;
    void           *SecurityDescriptor;
    void           *SecurityQualityOfService;
    uint32_t        DesiredAccess;
    uint32_t        GrantedAccess;
    uint32_t       *Disposition;
    void          **ResultObject;
    void           *CallContext;
    void           *RootObjectContext;
    void           *Transaction;
    uintptr_t       Version;
} REG_CREATE_KEY_INFORMATION;

typedef NTSTATUS (*PEX_CALLBACK_FUNCTION)(void *CallbackContext,
                                          void *Argument1,
                                          void *Argument2);

_Static_assert(offsetof(DRIVER_OBJECT, DriverUnload) == 0x68, "DRIVER_OBJECT.DriverUnload");
_Static_assert(offsetof(REG_SET_VALUE_KEY_INFORMATION, ValueName) == 0x08, "ValueName");
_Static_assert(offsetof(REG_SET_VALUE_KEY_INFORMATION, Data) == 0x18, "Data");
_Static_assert(offsetof(REG_SET_VALUE_KEY_INFORMATION, DataSize) == 0x20, "DataSize");

#pragma dylib(ntoskrnl, "ntoskrnl.exe")
#pragma binding(ntoskrnl::CmRegisterCallbackEx, "CmRegisterCallbackEx")
#pragma binding(ntoskrnl::CmUnRegisterCallback, "CmUnRegisterCallback")
#pragma binding(ntoskrnl::CmCallbackGetKeyObjectIDEx, "CmCallbackGetKeyObjectIDEx")
#pragma binding(ntoskrnl::CmCallbackReleaseKeyObjectIDEx, "CmCallbackReleaseKeyObjectIDEx")
#pragma binding(ntoskrnl::RtlInitUnicodeString, "RtlInitUnicodeString")
#pragma binding(ntoskrnl::DbgPrintEx, "DbgPrintEx")

NTSTATUS CmRegisterCallbackEx(PEX_CALLBACK_FUNCTION Function,
                              const UNICODE_STRING *Altitude,
                              void *Driver,
                              void *Context,
                              int64_t *Cookie,
                              void *Reserved);
NTSTATUS CmUnRegisterCallback(int64_t Cookie);
NTSTATUS CmCallbackGetKeyObjectIDEx(int64_t *Cookie,
                                    void *Object,
                                    uintptr_t *ObjectID,
                                    const UNICODE_STRING **ObjectName,
                                    uint32_t Flags);
void     CmCallbackReleaseKeyObjectIDEx(const UNICODE_STRING *ObjectName);
void     RtlInitUnicodeString(UNICODE_STRING *DestinationString, const WCHAR *SourceString);
uint32_t DbgPrintEx(uint32_t ComponentId, uint32_t Level, const char *Format, ...);

static int64_t g_Cookie = 0;
static volatile uint64_t g_EventsSeen = 0;
static volatile uint64_t g_EventsBlocked = 0;

static WCHAR ascii_lower(WCHAR c) {
    return (c >= L'A' && c <= L'Z') ? (WCHAR)(c + (L'a' - L'A')) : c;
}

static int ustr_equals_ci(const UNICODE_STRING *us, const WCHAR *lit) {
    if (!us || !us->Buffer) return 0;
    size_t n = us->Length / sizeof(WCHAR);
    size_t i = 0;
    while (i < n && lit[i] != 0) {
        if (ascii_lower(us->Buffer[i]) != ascii_lower(lit[i])) return 0;
        i++;
    }
    return i == n && lit[i] == 0;
}

static void log_key_action(uint32_t level, const char *action, void *keyObj,
                           const UNICODE_STRING *valName) {
    if (!keyObj) return;
    const UNICODE_STRING *keyName = NULL;
    __try {
        NTSTATUS st = CmCallbackGetKeyObjectIDEx(&g_Cookie, keyObj, NULL, &keyName, 0);
        if (!NT_SUCCESS(st) || !keyName) __leave;
        if (valName) {
            DbgPrintEx(DPFLTR_IHVDRIVER_ID, level,
                       "badc-reg: %s key=%wZ value=%wZ\n", action, keyName, valName);
        } else {
            DbgPrintEx(DPFLTR_IHVDRIVER_ID, level,
                       "badc-reg: %s key=%wZ\n", action, keyName);
        }
    } __finally {
        if (keyName) {
            CmCallbackReleaseKeyObjectIDEx(keyName);
        }
    }
}

static NTSTATUS RegistryCallback(void *CallbackContext, void *Argument1, void *Argument2) {
    (void)CallbackContext;
    uintptr_t notifyClass = (uintptr_t)Argument1;
    g_EventsSeen++;
    NTSTATUS status = STATUS_SUCCESS;

    /* Configuration Manager notification structs can reference caller buffers;
     * guard field inspection with SEH so a fault logs rather than bugchecks. */
    __try {
        switch (notifyClass) {
        case RegNtPreSetValueKey: {
            REG_SET_VALUE_KEY_INFORMATION *info = (REG_SET_VALUE_KEY_INFORMATION *)Argument2;
            if (!info) break;
            if (ustr_equals_ci(info->ValueName, L"BadcProtected")) {
                g_EventsBlocked++;
                log_key_action(DPFLTR_WARNING_LEVEL, "BLOCK SetValue", info->Object, info->ValueName);
                status = STATUS_ACCESS_DENIED;
                break;
            }
            DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_TRACE_LEVEL,
                       "badc-reg: SetValue value=%wZ type=%u size=%u\n",
                       info->ValueName, info->Type, info->DataSize);
            break;
        }

        case RegNtPreDeleteValueKey: {
            REG_DELETE_VALUE_KEY_INFORMATION *info = (REG_DELETE_VALUE_KEY_INFORMATION *)Argument2;
            if (!info) break;
            if (ustr_equals_ci(info->ValueName, L"BadcProtected")) {
                g_EventsBlocked++;
                log_key_action(DPFLTR_WARNING_LEVEL, "BLOCK DeleteValue", info->Object, info->ValueName);
                status = STATUS_ACCESS_DENIED;
                break;
            }
            log_key_action(DPFLTR_TRACE_LEVEL, "DeleteValue", info->Object, info->ValueName);
            break;
        }

        case RegNtPreDeleteKey: {
            REG_DELETE_KEY_INFORMATION *info = (REG_DELETE_KEY_INFORMATION *)Argument2;
            if (info) {
                log_key_action(DPFLTR_INFO_LEVEL, "DeleteKey", info->Object, NULL);
            }
            break;
        }

        case RegNtPreCreateKeyEx: {
            REG_CREATE_KEY_INFORMATION *info = (REG_CREATE_KEY_INFORMATION *)Argument2;
            if (info && info->CompleteName) {
                DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_INFO_LEVEL,
                           "badc-reg: CreateKeyEx name=%wZ access=0x%08X\n",
                           info->CompleteName, info->DesiredAccess);
            }
            break;
        }

        case RegNtPreOpenKeyEx: {
            REG_CREATE_KEY_INFORMATION *info = (REG_CREATE_KEY_INFORMATION *)Argument2;
            if (info && info->CompleteName) {
                DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_TRACE_LEVEL,
                           "badc-reg: OpenKeyEx name=%wZ access=0x%08X\n",
                           info->CompleteName, info->DesiredAccess);
            }
            break;
        }

        default:
            break;
        }
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_ERROR_LEVEL,
                   "badc-reg: caught exception 0x%08lX on notifyClass=%llu\n",
                   GetExceptionCode(), (unsigned long long)notifyClass);
        status = STATUS_SUCCESS;
    }
    return status;
}

static void RegDriverUnload(DRIVER_OBJECT *DriverObject) {
    (void)DriverObject;
    NTSTATUS st = STATUS_SUCCESS;
    if (g_Cookie != 0) {
        st = CmUnRegisterCallback(g_Cookie);
        g_Cookie = 0;
    }
    DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_INFO_LEVEL,
               "badc-reg: unloaded (unregister=0x%08X seen=%llu blocked=%llu)\n",
               (unsigned int)st,
               (unsigned long long)g_EventsSeen,
               (unsigned long long)g_EventsBlocked);
}

NTSTATUS DriverEntry(DRIVER_OBJECT *DriverObject, UNICODE_STRING *RegistryPath) {
    DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_INFO_LEVEL,
               "badc-reg: DriverEntry (drv=%p reg=%wZ)\n", DriverObject, RegistryPath);
    UNICODE_STRING altitude;
    RtlInitUnicodeString(&altitude, L"360000");

    NTSTATUS st = CmRegisterCallbackEx(RegistryCallback, &altitude, DriverObject,
                                       NULL, &g_Cookie, NULL);
    if (!NT_SUCCESS(st)) {
        DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_ERROR_LEVEL,
                   "badc-reg: CmRegisterCallbackEx(alt=%wZ) failed (status=0x%08X)\n",
                   &altitude, (unsigned int)st);
        return st;
    }
    DriverObject->DriverUnload = RegDriverUnload;
    DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_INFO_LEVEL,
               "badc-reg: callback registered at altitude %wZ (cookie=0x%llX)\n",
               &altitude, (unsigned long long)g_Cookie);
    return STATUS_SUCCESS;
}
