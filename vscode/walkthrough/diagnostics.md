# Diagnostics

- badc checks the active file's project when it is opened or saved, and
  as it changes with `badc.diagnostics.mode` set to `onType`; the findings
  are in the Problems panel.
- A finding carries its code, such as `B2001`. The Quick Fix **Explain
  B2001** opens its entry in badc's diagnostic catalog beside the editor,
  as `badc --explain B2001` prints it.
- **badc: Explain Diagnostic** takes a code or a name.
