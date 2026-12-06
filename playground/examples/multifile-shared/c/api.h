#pragma once
#include <stddef.h>
#include <stdint.h>

uint32_t fnv1a_32(const uint8_t *data, size_t len);
uint32_t checksum_tagged(uint32_t tag, const uint8_t *data, size_t len);
