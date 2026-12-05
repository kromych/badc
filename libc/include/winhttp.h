#pragma once
// winhttp.h -- Windows HTTP Services client API subset, bound to winhttp.dll.
#ifdef _WIN32
#include <windows.h>

typedef LPVOID HINTERNET;
typedef HINTERNET *LPHINTERNET;

typedef WORD INTERNET_PORT;
typedef INTERNET_PORT *LPINTERNET_PORT;

typedef int INTERNET_SCHEME;
typedef INTERNET_SCHEME *LPINTERNET_SCHEME;

#define INTERNET_SCHEME_HTTP  1
#define INTERNET_SCHEME_HTTPS 2

#define INTERNET_DEFAULT_PORT       0
#define INTERNET_DEFAULT_HTTP_PORT  80
#define INTERNET_DEFAULT_HTTPS_PORT 443

#define WINHTTP_ACCESS_TYPE_DEFAULT_PROXY   0
#define WINHTTP_ACCESS_TYPE_NO_PROXY        1
#define WINHTTP_ACCESS_TYPE_NAMED_PROXY     3
#define WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY 4

#define WINHTTP_NO_PROXY_NAME         NULL
#define WINHTTP_NO_PROXY_BYPASS       NULL
#define WINHTTP_NO_REFERER            NULL
#define WINHTTP_DEFAULT_ACCEPT_TYPES  NULL
#define WINHTTP_NO_ADDITIONAL_HEADERS NULL
#define WINHTTP_NO_REQUEST_DATA       NULL
#define WINHTTP_HEADER_NAME_BY_INDEX  NULL
#define WINHTTP_NO_HEADER_INDEX       NULL

#define WINHTTP_FLAG_SECURE 0x00800000

#define WINHTTP_OPTION_REDIRECT_POLICY 88
#define WINHTTP_OPTION_REDIRECT_POLICY_NEVER                  0
#define WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP 1
#define WINHTTP_OPTION_REDIRECT_POLICY_ALWAYS                 2

#define WINHTTP_QUERY_STATUS_CODE 19
#define WINHTTP_QUERY_FLAG_NUMBER 0x20000000

// URL_COMPONENTS (winhttp.h): parsed URL fields returned by WinHttpCrackUrl.
typedef struct {
    DWORD           dwStructSize;
    LPWSTR          lpszScheme;
    DWORD           dwSchemeLength;
    INTERNET_SCHEME nScheme;
    LPWSTR          lpszHostName;
    DWORD           dwHostNameLength;
    INTERNET_PORT   nPort;
    LPWSTR          lpszUserName;
    DWORD           dwUserNameLength;
    LPWSTR          lpszPassword;
    DWORD           dwPasswordLength;
    LPWSTR          lpszUrlPath;
    DWORD           dwUrlPathLength;
    LPWSTR          lpszExtraInfo;
    DWORD           dwExtraInfoLength;
} URL_COMPONENTS, *LPURL_COMPONENTS;
typedef URL_COMPONENTS URL_COMPONENTSW, *LPURL_COMPONENTSW;

#pragma dylib(winhttp, "winhttp.dll")
#pragma binding(winhttp::WinHttpCrackUrl,        "WinHttpCrackUrl")
#pragma binding(winhttp::WinHttpOpen,            "WinHttpOpen")
#pragma binding(winhttp::WinHttpSetOption,       "WinHttpSetOption")
#pragma binding(winhttp::WinHttpConnect,         "WinHttpConnect")
#pragma binding(winhttp::WinHttpOpenRequest,     "WinHttpOpenRequest")
#pragma binding(winhttp::WinHttpSendRequest,     "WinHttpSendRequest")
#pragma binding(winhttp::WinHttpReceiveResponse, "WinHttpReceiveResponse")
#pragma binding(winhttp::WinHttpQueryHeaders,    "WinHttpQueryHeaders")
#pragma binding(winhttp::WinHttpReadData,        "WinHttpReadData")
#pragma binding(winhttp::WinHttpCloseHandle,     "WinHttpCloseHandle")

BOOL WinHttpCrackUrl(LPCWSTR pwszUrl, DWORD dwUrlLength, DWORD dwFlags,
                     LPURL_COMPONENTS lpUrlComponents);
HINTERNET WinHttpOpen(LPCWSTR pszAgentW, DWORD dwAccessType,
                      LPCWSTR pszProxyW, LPCWSTR pszProxyBypassW,
                      DWORD dwFlags);
BOOL WinHttpSetOption(HINTERNET hInternet, DWORD dwOption, LPVOID lpBuffer,
                      DWORD dwBufferLength);
HINTERNET WinHttpConnect(HINTERNET hSession, LPCWSTR pswzServerName,
                         INTERNET_PORT nServerPort, DWORD dwReserved);
HINTERNET WinHttpOpenRequest(HINTERNET hConnect, LPCWSTR pwszVerb,
                             LPCWSTR pwszObjectName, LPCWSTR pwszVersion,
                             LPCWSTR pwszReferrer, LPCWSTR *ppwszAcceptTypes,
                             DWORD dwFlags);
BOOL WinHttpSendRequest(HINTERNET hRequest, LPCWSTR lpszHeaders,
                        DWORD dwHeadersLength, LPVOID lpOptional,
                        DWORD dwOptionalLength, DWORD dwTotalLength,
                        DWORD_PTR dwContext);
BOOL WinHttpReceiveResponse(HINTERNET hRequest, LPVOID lpReserved);
BOOL WinHttpQueryHeaders(HINTERNET hRequest, DWORD dwInfoLevel,
                         LPCWSTR pwszName, LPVOID lpBuffer,
                         LPDWORD lpdwBufferLength, LPDWORD lpdwIndex);
BOOL WinHttpReadData(HINTERNET hRequest, LPVOID lpBuffer,
                     DWORD dwNumberOfBytesToRead,
                     LPDWORD lpdwNumberOfBytesRead);
BOOL WinHttpCloseHandle(HINTERNET hInternet);
#endif
