// A UEFI application: the firmware calls efi_main with the image's handle
// and the system table, and the program prints through the console's
// OutputString, which takes UTF-16.
module uefi;

struct TableHeader
{
    ulong signature;
    uint revision;
    uint header_size;
    uint crc32;
    uint reserved;
}

alias Reset = fn ulong(SimpleTextOutput* self, bool extended);
alias OutputString = fn ulong(SimpleTextOutput* self, ushort* text);

struct SimpleTextOutput
{
    Reset reset;
    OutputString output_string;
}

struct SystemTable
{
    TableHeader hdr;
    ushort* firmware_vendor;
    uint firmware_revision;
    void* console_in_handle;
    void* con_in;
    void* console_out_handle;
    SimpleTextOutput* con_out;
}

ushort[*] hello = { 'H', 'e', 'l', 'l', 'o', ' ', 'f', 'r', 'o', 'm', ' ', 'C', '3', '!', '\r', '\n', 0 };

fn ulong efi_main(void* image, SystemTable* st) @export("efi_main")
{
    st.con_out.output_string(st.con_out, &hello);
    return 0;
}
