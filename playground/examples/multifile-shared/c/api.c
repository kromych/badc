#include "api.h"

uint32_t checksum_tagged(uint32_t tag, const uint8_t *data, size_t len) {
    return (tag * 2654435761u) ^ fnv1a_32(data, len);
}
