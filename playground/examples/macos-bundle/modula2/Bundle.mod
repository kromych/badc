IMPLEMENTATION MODULE Bundle;

PROCEDURE ["C"] bundle_api_version(): CARDINAL;
BEGIN
  RETURN 1
END bundle_api_version;

PROCEDURE ["C"] bundle_transform(x, scale: LONGINT): LONGINT;
BEGIN
  RETURN x * scale + 1
END bundle_transform;

END Bundle.
