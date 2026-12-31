
inline_recursive_frame_bound.aarch64:	file format elf64-littleaarch64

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

<rec>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x110
               	str	x20, [sp]
               	add	x3, sp, #0x10
               	mov	x2, #0x0                // =0
               	adrp	x16, <page>
               	ldr	q0, [x16]
               	movi	v1.4s, #0x4
               	dup	v2.4s, w1
               	movi	v3.4s, #0x3
               	movi	v4.4s, #0x1
               	add	v5.4s, v2.4s, v0.4s
               	mul	v5.4s, v5.4s, v3.4s
               	add	v5.4s, v5.4s, v4.4s
               	str	q5, [x3, x2]
               	add	v0.4s, v0.4s, v1.4s
               	add	x2, x2, #0x10
               	cmp	x2, #0x100
               	b.ne	<addr>
               	add	x3, sp, #0x10
               	mov	x2, #0x0                // =0
               	movi	v0.2d, #0000000000000000
               	ldr	q1, [x3, x2]
               	add	v0.4s, v0.4s, v1.4s
               	add	x2, x2, #0x10
               	cmp	x2, #0x100
               	b.ne	<addr>
               	addv	s0, v0.4s
               	smov	x20, v0.s[0]
               	str	w20, [x0]
               	cmp	w1, #0x0
               	b.gt	<addr>
               	mov	x0, x20
               	ldr	x20, [sp]
               	add	sp, sp, #0x110
               	ldp	x29, x30, [sp], #0x10
               	ret
               	sub	x1, x1, #0x1
               	bl	<addr>
               	add	x0, x20, x0
               	ldr	x20, [sp]
               	add	sp, sp, #0x110
               	ldp	x29, x30, [sp], #0x10
               	ret

<once>:
               	add	x0, x0, x0, lsl #1
               	add	x0, x0, #0x1
               	add	x0, x0, #0x7
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	mov	x1, #0x0                // =0
               	str	w1, [sp, #0x8]
               	add	x0, sp, #0x8
               	bl	<addr>
               	mov	x17, #0x17e0            // =6112
               	cmp	w0, w17
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrsw	x0, [sp, #0x8]
               	mov	x17, #0x17e0            // =6112
               	cmp	w0, w17
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
