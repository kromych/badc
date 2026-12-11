/* Windows Filtering Platform (WFP) Network Callout Driver (.sys).
 *
 * Registers an ALE outbound IPv4 connection callout with the Base Filtering
 * Engine (BFE) through `fwpkclnt.sys`, with SEH guards and verbose DbgPrintEx
 * tracing:
 *   - DriverEntry uses __try/__finally to abort any open BFE transaction and
 *     tear down partial registrations automatically on error or __leave
 *   - WfpClassifyFn wraps incoming value array inspection in
 *     __try/__except (EXCEPTION_EXECUTE_HANDLER), logging GetExceptionCode()
 *     rather than crashing the TCP/IP stack
 *   - Blocks outbound connections to TCP/UDP port 23 (Telnet) while permitting
 *     and tracing other outbound IPv4 connections
 *   - DriverUnload deletes filter, callout, sublayer, closes the engine,
 *     unregisters the callout, and deletes the device object cleanly.
 *
 * Imports resolve directly against ntoskrnl.exe and fwpkclnt.sys. */

#pragma subsystem(driver)
#pragma entrypoint(DriverEntry)

#include <excpt.h>
#include <stddef.h>
#include <stdint.h>

typedef int32_t NTSTATUS;
typedef uint8_t BOOLEAN;
typedef uint16_t WCHAR;
typedef void *HANDLE;

#define STATUS_SUCCESS                    ((NTSTATUS)0x00000000L)
#define NT_SUCCESS(s)                     ((NTSTATUS)(s) >= 0)

#define FILE_DEVICE_NETWORK               0x00000012u
#define DO_DEVICE_INITIALIZING            0x00000080u

#define RPC_C_AUTHN_DEFAULT               0xFFFFFFFFu
#define FWPM_SESSION_FLAG_DYNAMIC         0x00000001u
#define FWP_EMPTY                         0u

#define FWP_ACTION_BLOCK                  0x00001001u
#define FWP_ACTION_PERMIT                 0x00001002u
#define FWP_ACTION_CALLOUT_TERMINATING    0x00005000u
#define FWPS_RIGHT_ACTION_WRITE           0x00000001u

#define FWPS_CALLOUT_NOTIFY_ADD_FILTER    0u
#define FWPS_CALLOUT_NOTIFY_DELETE_FILTER 1u

/* Field indices at FWPM_LAYER_ALE_AUTH_CONNECT_V4 (fwpsk.h). */
#define FWPS_FIELD_ALE_AUTH_CONNECT_V4_IP_REMOTE_ADDRESS 2u
#define FWPS_FIELD_ALE_AUTH_CONNECT_V4_IP_REMOTE_PORT    4u
#define FWPS_FIELD_ALE_AUTH_CONNECT_V4_IP_PROTOCOL       5u

#define BLOCKED_PORT                      23u /* Telnet */

#define DPFLTR_IHVDRIVER_ID               77u
#define DPFLTR_ERROR_LEVEL                0u
#define DPFLTR_WARNING_LEVEL              1u
#define DPFLTR_TRACE_LEVEL                2u
#define DPFLTR_INFO_LEVEL                 3u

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

typedef struct _DRIVER_OBJECT DRIVER_OBJECT;
typedef struct _DEVICE_OBJECT DEVICE_OBJECT;
typedef void (*PDRIVER_UNLOAD)(DRIVER_OBJECT *DriverObject);

struct _DRIVER_OBJECT {
    char           _header_pad[0x68];
    PDRIVER_UNLOAD DriverUnload;
};

struct _DEVICE_OBJECT {
    char     _pad0[0x30];
    uint32_t Flags;
};

typedef struct _FWP_BYTE_BLOB {
    uint32_t size;
    uint8_t *data;
} FWP_BYTE_BLOB;

typedef struct _FWP_VALUE0 {
    uint32_t type;
    uint32_t _pad;
    union {
        uint8_t   uint8;
        uint16_t  uint16;
        uint32_t  uint32;
        uint64_t *uint64;
        void     *ptr;
    };
} FWP_VALUE0;

typedef struct _FWPM_DISPLAY_DATA0 {
    WCHAR *name;
    WCHAR *description;
} FWPM_DISPLAY_DATA0;

typedef struct _FWPM_SESSION0 {
    GUID               sessionKey;
    FWPM_DISPLAY_DATA0 displayData;
    uint32_t           flags;
    uint32_t           txnWaitTimeoutInMSec;
    uint32_t           processId;
    uint32_t           _pad0;
    void              *sid;
    WCHAR             *username;
    BOOLEAN            kernelMode;
    uint8_t            _pad1[7];
} FWPM_SESSION0;

typedef struct _FWPM_SUBLAYER0 {
    GUID               subLayerKey;
    FWPM_DISPLAY_DATA0 displayData;
    uint16_t           flags;
    uint16_t           _pad0[3];
    GUID              *providerKey;
    FWP_BYTE_BLOB      providerData;
    uint16_t           weight;
    uint16_t           _pad1[3];
} FWPM_SUBLAYER0;

typedef struct _FWPM_CALLOUT0 {
    GUID               calloutKey;
    FWPM_DISPLAY_DATA0 displayData;
    uint32_t           flags;
    uint32_t           _pad0;
    GUID              *providerKey;
    FWP_BYTE_BLOB      providerData;
    GUID               applicableLayer;
    uint32_t           calloutId;
    uint32_t           _pad1;
} FWPM_CALLOUT0;

typedef struct _FWPM_ACTION0 {
    uint32_t type;
    GUID     calloutKey;
} FWPM_ACTION0;

typedef struct _FWPM_FILTER0 {
    GUID               filterKey;
    FWPM_DISPLAY_DATA0 displayData;
    uint32_t           flags;
    uint32_t           _pad0;
    GUID              *providerKey;
    FWP_BYTE_BLOB      providerData;
    GUID               layerKey;
    GUID               subLayerKey;
    FWP_VALUE0         weight;
    uint32_t           numFilterConditions;
    uint32_t           _pad1;
    void              *filterCondition;
    FWPM_ACTION0       action;
    uint32_t           _pad2;
    union {
        uint64_t rawContext;
        GUID     providerContextKey;
    };
    GUID              *reserved;
    uint64_t           filterId;
    FWP_VALUE0         effectiveWeight;
} FWPM_FILTER0;

typedef struct _FWPS_INCOMING_VALUES0 {
    uint16_t    layerId;
    uint16_t    _pad0;
    uint32_t    valueCount;
    FWP_VALUE0 *incomingValue;
} FWPS_INCOMING_VALUES0;

typedef struct _FWPS_CLASSIFY_OUT0 {
    uint32_t actionType;
    uint32_t _pad0;
    uint64_t outContext;
    uint64_t filterId;
    uint32_t calloutId;
    uint32_t flags;
    uint32_t rights;
    uint32_t _pad1;
} FWPS_CLASSIFY_OUT0;

typedef void (*FWPS_CALLOUT_CLASSIFY_FN1)(
    const FWPS_INCOMING_VALUES0 *inFixedValues,
    const void *inMetaValues,
    void *layerData,
    const void *classifyContext,
    const void *filter,
    uint64_t flowContext,
    FWPS_CLASSIFY_OUT0 *classifyOut);

typedef NTSTATUS (*FWPS_CALLOUT_NOTIFY_FN1)(
    uint32_t notifyType,
    const GUID *filterKey,
    void *filter);

typedef void (*FWPS_CALLOUT_FLOW_DELETE_NOTIFY_FN0)(
    uint16_t layerId,
    uint32_t calloutId,
    uint64_t flowContext);

typedef struct _FWPS_CALLOUT1 {
    GUID                                calloutKey;
    uint32_t                            flags;
    uint32_t                            _pad0;
    FWPS_CALLOUT_CLASSIFY_FN1           classifyFn;
    FWPS_CALLOUT_NOTIFY_FN1             notifyFn;
    FWPS_CALLOUT_FLOW_DELETE_NOTIFY_FN0 flowDeleteFn;
} FWPS_CALLOUT1;

_Static_assert(sizeof(FWP_VALUE0) == 0x10, "sizeof(FWP_VALUE0)");
_Static_assert(sizeof(FWPS_CALLOUT1) == 0x30, "sizeof(FWPS_CALLOUT1)");
_Static_assert(sizeof(FWPS_CLASSIFY_OUT0) == 0x28, "sizeof(FWPS_CLASSIFY_OUT0)");
_Static_assert(sizeof(FWPM_SUBLAYER0) == 0x48, "sizeof(FWPM_SUBLAYER0)");
_Static_assert(sizeof(FWPM_CALLOUT0) == 0x58, "sizeof(FWPM_CALLOUT0)");
_Static_assert(offsetof(FWPM_FILTER0, action) == 0x80, "FWPM_FILTER0.action");
_Static_assert(offsetof(FWPM_FILTER0, filterId) == 0xB0, "FWPM_FILTER0.filterId");

#pragma dylib(ntoskrnl, "ntoskrnl.exe")
#pragma binding(ntoskrnl::IoCreateDevice, "IoCreateDevice")
#pragma binding(ntoskrnl::IoDeleteDevice, "IoDeleteDevice")
#pragma binding(ntoskrnl::DbgPrintEx, "DbgPrintEx")

NTSTATUS IoCreateDevice(DRIVER_OBJECT *DriverObject, uint32_t DeviceExtensionSize,
                        void *DeviceName, uint32_t DeviceType,
                        uint32_t DeviceCharacteristics, BOOLEAN Exclusive,
                        DEVICE_OBJECT **DeviceObject);
void     IoDeleteDevice(DEVICE_OBJECT *DeviceObject);
uint32_t DbgPrintEx(uint32_t ComponentId, uint32_t Level, const char *Format, ...);

#pragma dylib(fwpkclnt, "fwpkclnt.sys")
#pragma binding(fwpkclnt::FwpsCalloutRegister1, "FwpsCalloutRegister1")
#pragma binding(fwpkclnt::FwpsCalloutUnregisterById0, "FwpsCalloutUnregisterById0")
#pragma binding(fwpkclnt::FwpmEngineOpen0, "FwpmEngineOpen0")
#pragma binding(fwpkclnt::FwpmEngineClose0, "FwpmEngineClose0")
#pragma binding(fwpkclnt::FwpmTransactionBegin0, "FwpmTransactionBegin0")
#pragma binding(fwpkclnt::FwpmTransactionCommit0, "FwpmTransactionCommit0")
#pragma binding(fwpkclnt::FwpmTransactionAbort0, "FwpmTransactionAbort0")
#pragma binding(fwpkclnt::FwpmSubLayerAdd0, "FwpmSubLayerAdd0")
#pragma binding(fwpkclnt::FwpmSubLayerDeleteByKey0, "FwpmSubLayerDeleteByKey0")
#pragma binding(fwpkclnt::FwpmCalloutAdd0, "FwpmCalloutAdd0")
#pragma binding(fwpkclnt::FwpmCalloutDeleteById0, "FwpmCalloutDeleteById0")
#pragma binding(fwpkclnt::FwpmFilterAdd0, "FwpmFilterAdd0")
#pragma binding(fwpkclnt::FwpmFilterDeleteById0, "FwpmFilterDeleteById0")

NTSTATUS FwpsCalloutRegister1(void *deviceObject, const FWPS_CALLOUT1 *callout,
                              uint32_t *calloutId);
NTSTATUS FwpsCalloutUnregisterById0(uint32_t calloutId);
NTSTATUS FwpmEngineOpen0(const WCHAR *serverName, uint32_t authnService,
                         void *authIdentity, const FWPM_SESSION0 *session,
                         HANDLE *engineHandle);
NTSTATUS FwpmEngineClose0(HANDLE engineHandle);
NTSTATUS FwpmTransactionBegin0(HANDLE engineHandle, uint32_t flags);
NTSTATUS FwpmTransactionCommit0(HANDLE engineHandle);
NTSTATUS FwpmTransactionAbort0(HANDLE engineHandle);
NTSTATUS FwpmSubLayerAdd0(HANDLE engineHandle, const FWPM_SUBLAYER0 *subLayer, void *sd);
NTSTATUS FwpmSubLayerDeleteByKey0(HANDLE engineHandle, const GUID *key);
NTSTATUS FwpmCalloutAdd0(HANDLE engineHandle, const FWPM_CALLOUT0 *callout,
                         void *sd, uint32_t *id);
NTSTATUS FwpmCalloutDeleteById0(HANDLE engineHandle, uint32_t id);
NTSTATUS FwpmFilterAdd0(HANDLE engineHandle, const FWPM_FILTER0 *filter,
                        void *sd, uint64_t *id);
NTSTATUS FwpmFilterDeleteById0(HANDLE engineHandle, uint64_t id);

/* Standard Windows WFP layer: FWPM_LAYER_ALE_AUTH_CONNECT_V4
 * {c38d57d1-05a7-4c33-904f-7fbceee60e82} */
static const GUID LAYER_ALE_AUTH_CONNECT_V4 = {
    0xc38d57d1u, 0x05a7u, 0x4c33u,
    { 0x90u, 0x4fu, 0x7fu, 0xbcu, 0xeeu, 0xe6u, 0x0eu, 0x82u }
};

/* Custom GUIDs for this callout driver's sublayer and callout. */
static const GUID BADC_WFP_SUBLAYER_GUID = {
    0x7c2a9b10u, 0x4e11u, 0x48a2u,
    { 0x81u, 0x5cu, 0x19u, 0x42u, 0x77u, 0xa0u, 0x31u, 0x01u }
};

static const GUID BADC_WFP_CALLOUT_GUID = {
    0x7c2a9b10u, 0x4e11u, 0x48a2u,
    { 0x81u, 0x5cu, 0x19u, 0x42u, 0x77u, 0xa0u, 0x31u, 0x02u }
};

static DEVICE_OBJECT *g_DeviceObject = NULL;
static HANDLE g_EngineHandle = NULL;
static uint32_t g_RegCalloutId = 0;
static uint32_t g_AddCalloutId = 0;
static uint64_t g_FilterId = 0;
static volatile uint64_t g_Permitted = 0;
static volatile uint64_t g_Blocked = 0;

static void kmem_zero(void *dst, size_t n) {
    uint8_t *p = (uint8_t *)dst;
    for (size_t i = 0; i < n; i++) p[i] = 0;
}

static void WfpClassifyFn(const FWPS_INCOMING_VALUES0 *inFixedValues,
                          const void *inMetaValues,
                          void *layerData,
                          const void *classifyContext,
                          const void *filter,
                          uint64_t flowContext,
                          FWPS_CLASSIFY_OUT0 *classifyOut) {
    (void)inMetaValues;
    (void)layerData;
    (void)classifyContext;
    (void)filter;
    (void)flowContext;

    if (!classifyOut || !(classifyOut->rights & FWPS_RIGHT_ACTION_WRITE)) {
        return;
    }

    __try {
        uint32_t remoteIp = 0;
        uint16_t remotePort = 0;
        uint8_t proto = 0;
        if (inFixedValues && inFixedValues->incomingValue &&
            inFixedValues->valueCount > FWPS_FIELD_ALE_AUTH_CONNECT_V4_IP_PROTOCOL) {
            remoteIp = inFixedValues->incomingValue[FWPS_FIELD_ALE_AUTH_CONNECT_V4_IP_REMOTE_ADDRESS].uint32;
            remotePort = inFixedValues->incomingValue[FWPS_FIELD_ALE_AUTH_CONNECT_V4_IP_REMOTE_PORT].uint16;
            proto = inFixedValues->incomingValue[FWPS_FIELD_ALE_AUTH_CONNECT_V4_IP_PROTOCOL].uint8;
        }

        if (remotePort == BLOCKED_PORT) {
            g_Blocked++;
            classifyOut->actionType = FWP_ACTION_BLOCK;
            classifyOut->rights &= ~FWPS_RIGHT_ACTION_WRITE;
            DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_WARNING_LEVEL,
                       "badc-wfp: BLOCK %u.%u.%u.%u:%u proto=%u (blocked=%llu)\n",
                       (remoteIp >> 24) & 0xFFu, (remoteIp >> 16) & 0xFFu,
                       (remoteIp >> 8) & 0xFFu, remoteIp & 0xFFu,
                       (unsigned int)remotePort, (unsigned int)proto,
                       (unsigned long long)g_Blocked);
            __leave;
        }

        g_Permitted++;
        classifyOut->actionType = FWP_ACTION_PERMIT;
        DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_TRACE_LEVEL,
                   "badc-wfp: PERMIT %u.%u.%u.%u:%u proto=%u (permitted=%llu)\n",
                   (remoteIp >> 24) & 0xFFu, (remoteIp >> 16) & 0xFFu,
                   (remoteIp >> 8) & 0xFFu, remoteIp & 0xFFu,
                   (unsigned int)remotePort, (unsigned int)proto,
                   (unsigned long long)g_Permitted);
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_ERROR_LEVEL,
                   "badc-wfp: exception 0x%08lX in WfpClassifyFn; defaulting to PERMIT\n",
                   GetExceptionCode());
        classifyOut->actionType = FWP_ACTION_PERMIT;
    }
}

static NTSTATUS WfpNotifyFn(uint32_t notifyType, const GUID *filterKey, void *filter) {
    (void)filterKey;
    (void)filter;
    if (notifyType == FWPS_CALLOUT_NOTIFY_ADD_FILTER) {
        DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_INFO_LEVEL, "badc-wfp: filter attached\n");
    } else if (notifyType == FWPS_CALLOUT_NOTIFY_DELETE_FILTER) {
        DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_INFO_LEVEL, "badc-wfp: filter detached\n");
    } else {
        DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_TRACE_LEVEL,
                   "badc-wfp: notifyType=%u\n", notifyType);
    }
    return STATUS_SUCCESS;
}

static void WfpTeardown(void) {
    DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_INFO_LEVEL,
               "badc-wfp: teardown (filterId=%llu addId=%u regId=%u)\n",
               (unsigned long long)g_FilterId, g_AddCalloutId, g_RegCalloutId);
    if (g_EngineHandle) {
        if (g_FilterId) {
            FwpmFilterDeleteById0(g_EngineHandle, g_FilterId);
            g_FilterId = 0;
        }
        if (g_AddCalloutId) {
            FwpmCalloutDeleteById0(g_EngineHandle, g_AddCalloutId);
            g_AddCalloutId = 0;
        }
        FwpmSubLayerDeleteByKey0(g_EngineHandle, &BADC_WFP_SUBLAYER_GUID);
        FwpmEngineClose0(g_EngineHandle);
        g_EngineHandle = NULL;
    }
    if (g_RegCalloutId) {
        FwpsCalloutUnregisterById0(g_RegCalloutId);
        g_RegCalloutId = 0;
    }
    if (g_DeviceObject) {
        IoDeleteDevice(g_DeviceObject);
        g_DeviceObject = NULL;
    }
}

static void WfpUnload(DRIVER_OBJECT *DriverObject) {
    (void)DriverObject;
    WfpTeardown();
    DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_INFO_LEVEL,
               "badc-wfp: unloaded (permitted=%llu blocked=%llu)\n",
               (unsigned long long)g_Permitted, (unsigned long long)g_Blocked);
}

NTSTATUS DriverEntry(DRIVER_OBJECT *DriverObject, UNICODE_STRING *RegistryPath) {
    DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_INFO_LEVEL,
               "badc-wfp: DriverEntry (drv=%p reg=%wZ)\n", DriverObject, RegistryPath);

    NTSTATUS st = STATUS_SUCCESS;
    BOOLEAN inTxn = 0;

    __try {
        st = IoCreateDevice(DriverObject, 0, NULL, FILE_DEVICE_NETWORK,
                            0, 0, &g_DeviceObject);
        if (!NT_SUCCESS(st)) {
            DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_ERROR_LEVEL,
                       "badc-wfp: IoCreateDevice failed (status=0x%08X)\n", (unsigned int)st);
            __leave;
        }
        g_DeviceObject->Flags &= ~DO_DEVICE_INITIALIZING;

        FWPS_CALLOUT1 sCallout;
        kmem_zero(&sCallout, sizeof(sCallout));
        sCallout.calloutKey = BADC_WFP_CALLOUT_GUID;
        sCallout.classifyFn = WfpClassifyFn;
        sCallout.notifyFn = WfpNotifyFn;
        st = FwpsCalloutRegister1(g_DeviceObject, &sCallout, &g_RegCalloutId);
        if (!NT_SUCCESS(st)) {
            DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_ERROR_LEVEL,
                       "badc-wfp: FwpsCalloutRegister1 failed (status=0x%08X)\n",
                       (unsigned int)st);
            __leave;
        }
        DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_INFO_LEVEL,
                   "badc-wfp: registered callout regId=%u\n", g_RegCalloutId);

        FWPM_SESSION0 session;
        kmem_zero(&session, sizeof(session));
        session.flags = FWPM_SESSION_FLAG_DYNAMIC;
        st = FwpmEngineOpen0(NULL, RPC_C_AUTHN_DEFAULT, NULL, &session, &g_EngineHandle);
        if (!NT_SUCCESS(st)) {
            DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_ERROR_LEVEL,
                       "badc-wfp: FwpmEngineOpen0 failed (status=0x%08X)\n", (unsigned int)st);
            __leave;
        }

        st = FwpmTransactionBegin0(g_EngineHandle, 0);
        if (!NT_SUCCESS(st)) {
            DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_ERROR_LEVEL,
                       "badc-wfp: FwpmTransactionBegin0 failed (status=0x%08X)\n",
                       (unsigned int)st);
            __leave;
        }
        inTxn = 1;

        static WCHAR subLayerName[] = L"badc WFP Sublayer";
        static WCHAR calloutName[] = L"badc ALE Outbound Callout";
        static WCHAR filterName[] = L"badc Block Outbound Port 23";

        FWPM_SUBLAYER0 subLayer;
        kmem_zero(&subLayer, sizeof(subLayer));
        subLayer.subLayerKey = BADC_WFP_SUBLAYER_GUID;
        subLayer.displayData.name = subLayerName;
        subLayer.weight = 0x0100u;
        st = FwpmSubLayerAdd0(g_EngineHandle, &subLayer, NULL);
        if (!NT_SUCCESS(st)) {
            DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_ERROR_LEVEL,
                       "badc-wfp: FwpmSubLayerAdd0 failed (status=0x%08X)\n", (unsigned int)st);
            __leave;
        }

        FWPM_CALLOUT0 mCallout;
        kmem_zero(&mCallout, sizeof(mCallout));
        mCallout.calloutKey = BADC_WFP_CALLOUT_GUID;
        mCallout.displayData.name = calloutName;
        mCallout.applicableLayer = LAYER_ALE_AUTH_CONNECT_V4;
        st = FwpmCalloutAdd0(g_EngineHandle, &mCallout, NULL, &g_AddCalloutId);
        if (!NT_SUCCESS(st)) {
            DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_ERROR_LEVEL,
                       "badc-wfp: FwpmCalloutAdd0 failed (status=0x%08X)\n", (unsigned int)st);
            __leave;
        }

        FWPM_FILTER0 filter;
        kmem_zero(&filter, sizeof(filter));
        filter.displayData.name = filterName;
        filter.layerKey = LAYER_ALE_AUTH_CONNECT_V4;
        filter.subLayerKey = BADC_WFP_SUBLAYER_GUID;
        filter.weight.type = FWP_EMPTY;
        filter.action.type = FWP_ACTION_CALLOUT_TERMINATING;
        filter.action.calloutKey = BADC_WFP_CALLOUT_GUID;
        st = FwpmFilterAdd0(g_EngineHandle, &filter, NULL, &g_FilterId);
        if (!NT_SUCCESS(st)) {
            DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_ERROR_LEVEL,
                       "badc-wfp: FwpmFilterAdd0 failed (status=0x%08X)\n", (unsigned int)st);
            __leave;
        }

        st = FwpmTransactionCommit0(g_EngineHandle);
        if (!NT_SUCCESS(st)) {
            DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_ERROR_LEVEL,
                       "badc-wfp: FwpmTransactionCommit0 failed (status=0x%08X)\n",
                       (unsigned int)st);
            __leave;
        }
        inTxn = 0;

        DriverObject->DriverUnload = WfpUnload;
        DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_INFO_LEVEL,
                   "badc-wfp: ALE_AUTH_CONNECT_V4 callout active (addId=%u filterId=%llu)\n",
                   g_AddCalloutId, (unsigned long long)g_FilterId);
    } __finally {
        if (inTxn && g_EngineHandle) {
            DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_WARNING_LEVEL,
                       "badc-wfp: aborting BFE transaction (status=0x%08X)\n", (unsigned int)st);
            FwpmTransactionAbort0(g_EngineHandle);
        }
        if (!NT_SUCCESS(st) || AbnormalTermination()) {
            WfpTeardown();
        }
    }
    return st;
}
