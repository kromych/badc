/* A UEFI application: the firmware calls efi_main with the image's handle
   and the system table, and the program prints through the console's
   OutputString, which takes UTF-16. */
#include <stdint.h>

typedef uint64_t EFI_STATUS;
typedef void *EFI_HANDLE;
typedef uint16_t CHAR16;

typedef struct EFI_SIMPLE_TEXT_OUTPUT EFI_SIMPLE_TEXT_OUTPUT;
struct EFI_SIMPLE_TEXT_OUTPUT {
    EFI_STATUS (*Reset)(EFI_SIMPLE_TEXT_OUTPUT *self, uint8_t extended);
    EFI_STATUS (*OutputString)(EFI_SIMPLE_TEXT_OUTPUT *self, const CHAR16 *str);
};

typedef struct {
    uint64_t Signature;
    uint32_t Revision;
    uint32_t HeaderSize;
    uint32_t CRC32;
    uint32_t Reserved;
} EFI_TABLE_HEADER;

typedef struct {
    EFI_TABLE_HEADER Hdr;
    CHAR16 *FirmwareVendor;
    uint32_t FirmwareRevision;
    EFI_HANDLE ConsoleInHandle;
    void *ConIn;
    EFI_HANDLE ConsoleOutHandle;
    EFI_SIMPLE_TEXT_OUTPUT *ConOut;
} EFI_SYSTEM_TABLE;

EFI_STATUS efi_main(EFI_HANDLE image_handle, EFI_SYSTEM_TABLE *st) {
    (void)image_handle;
    static const CHAR16 msg[] = {
        'H','e','l','l','o',' ','f','r','o','m',' ','C','!','\r','\n', 0
    };
    if (st && st->ConOut && st->ConOut->OutputString) {
        st->ConOut->OutputString(st->ConOut, msg);
    }
    return 0; /* EFI_SUCCESS */
}
