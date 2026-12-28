
inline_asm_simd_named_register.aarch64:	file format elf64-littleaarch64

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

<pick>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x20
               	str	q0, [sp]
               	str	q1, [sp, #0x10]
               	ldr	q1, [sp]
               	ldr	q3, [sp, #0x10]
               	mov	v0.16b, v3.16b
               	add	v0.4s, v0.4s, v1.4s
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x20
               	mov	x7, sp
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x7]
               	add	x0, sp, #0x10
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	mov	w0, v0.s[0]
               	mov	w1, v0.s[3]
               	add	x0, x0, x1
               	sub	x0, x0, #0xd
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
