
float_constant_rounds_once.aarch64:	file format elf64-littleaarch64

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
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	adrp	x16, <addr>
               	ldr	s0, [x16, #0x50]
               	str	s0, [sp]
               	ldr	w0, [sp]
               	mov	x17, #0x1               // =1
               	movk	x17, #0x3f80, lsl #16
               	cmp	w0, w17
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	add	x3, x1, x0, lsl #2
               	ldr	w3, [x3]
               	ldr	w4, [x2, x0, lsl #2]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0xa
               	b.lo	<addr>
               	mov	x0, #0x2a               // =42
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, x0, #0x2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
