
byte_store_wide_merge.aarch64:	file format elf64-littleaarch64

Disassembly of section .text:

<_start>:
               	mov	x29, #0x0               // =0
               	add	x2, x0, #0x0
               	mov	x0, sp
               	mov	x1, <entry_off>
               	movk	x1, #0x0, lsl #16
               	b	<addr>
               	brk	#0x1
               	brk	#0x1

<store_be32>:
               	rev	w1, w1
               	str	w1, [x0]
               	ret

<store_le32>:
               	str	w1, [x0]
               	ret

<store_be64>:
               	rev	x1, x1
               	str	x1, [x0]
               	ret

<store_le16>:
               	strh	w1, [x0]
               	ret

<store_be24>:
               	mov	w2, w1
               	lsr	x3, x2, #16
               	strb	w3, [x0]
               	lsr	x2, x2, #8
               	strb	w2, [x0, #0x1]
               	strb	w1, [x0, #0x2]
               	ret

<main>:
               	mov	x0, #0x0                // =0
               	ret
