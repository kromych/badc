IMPLEMENTATION MODULE Bump;
IMPORT conv;
PROCEDURE Twice;
BEGIN
  INC(conv.calls); conv.calls := conv.calls * 2
END Twice;
END Bump.
