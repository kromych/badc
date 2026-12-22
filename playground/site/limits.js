// The project limits, which the page, the MCP server and the module share.
// The module reads this file when it is built and takes each value as one
// decimal integer.

// The source a compile takes, all files together, and their number. A
// language with one module per file gives a large example hundreds.
export const MAX_PROJECT_BYTES = 4194304;
export const MAX_PROJECT_FILES = 512;
// The same of a project the page saves, or a link carries. The saved
// projects share the browser's quota, about 5 MiB, and each save writes all
// of them.
export const MAX_SAVED_BYTES = 262144;
export const MAX_SAVED_FILES = 32;
