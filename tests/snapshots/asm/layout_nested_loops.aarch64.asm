
layout_nested_loops.aarch64:	file format elf64-littleaarch64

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

<main>:
               	mov	x2, #0x0                // =0
               	mov	x5, #0x5556             // =21846
               	movk	x5, #0x5555, lsl #16
               	mov	x0, x2
               	mov	x1, #0x0                // =0
               	b	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, w2
               	b.ge	<addr>
               	add	x3, x2, x1
               	sxtw	x3, w3
               	mul	x4, x3, x5
               	asr	x4, x4, #32
               	add	x4, x4, x4, lsr #63
               	add	x4, x4, x4, lsl #1
               	sub	x3, x3, x4
               	cbz	w3, <addr>
               	cmp	w1, #0x4
               	b.eq	<addr>
               	add	x0, x0, x1
               	b	<addr>
               	add	x0, x0, x2
               	add	x2, x2, #0x1
               	cmp	w2, #0x6
               	b.lt	<addr>
               	ret
