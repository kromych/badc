(* A Windows kernel driver (.sys): the kernel calls DriverEntry with the
   driver's object and its registry path; the driver names its unload
   routine and returns STATUS_SUCCESS. ["C"] gives DriverEntry the name
   the kernel looks it up by. *)
MODULE Driver;

FROM SYSTEM IMPORT ADDRESS, INTEGER16, INTEGER32, CARDINAL32, CARDINAL64;

TYPE
  PDriverObject = POINTER TO DriverObject;
  DriverUnload = PROCEDURE (PDriverObject);
  DriverObject = RECORD
    type, size: INTEGER16;
    deviceObject: ADDRESS;
    flags: CARDINAL32;
    driverStart: ADDRESS;
    driverSize: CARDINAL32;
    driverSection, driverExtension: ADDRESS;
    driverName: ARRAY [0 .. 1] OF CARDINAL64;
    hardwareDatabase, fastIoDispatch, driverInit, driverStartIo: ADDRESS;
    driverUnload: DriverUnload
  END;

VAR
  unloads: CARDINAL64;

PROCEDURE Unload(drv: PDriverObject);
BEGIN
  INC(unloads)
END Unload;

PROCEDURE ["C"] DriverEntry(driverObject: PDriverObject;
                            registryPath: ADDRESS): INTEGER32;
BEGIN
  IF driverObject # NIL THEN
    driverObject^.driverUnload := Unload
  END;
  RETURN 0 (* STATUS_SUCCESS *)
END DriverEntry;

BEGIN
END Driver.
