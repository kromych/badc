
a_pointer_member_of_a_struct_argument_reaches_the_callers_object.aarch64:	file format elf64-littleaarch64

Disassembly of section .text:

<_start>:
               	mov	x29, #0x0               // =0
               	mov	x0, sp
               	mov	x1, <entry_off>
               	movk	x1, #0x0, lsl #16
               	b	<addr>
               	brk	#0x1
               	brk	#0x1
               	brk	#0x1

<put>:
               	mov	x1, #0x2a               // =42
               	str	w1, [x0, #0x4]
               	ret

<get>:
               	ldrsw	x0, [x0, #0x4]
               	ret

<fill>:
               	mov	x2, #0x0                // =0
               	cmp	x1, #0x4
               	b.lt	<addr>
               	and	x2, x1, #0xfffffffffffffffe
               	lsl	x4, x2, #3
               	mov	x3, #0x0                // =0
               	movi	v0.2d, #0000000000000000
               	mov	x5, #0x1                // =1
               	mov	v0.d[1], x5
               	mov	x16, #0x2               // =2
               	dup	v1.2d, x16
               	mov	x16, #0xa               // =10
               	dup	v2.2d, x16
               	add	v3.2d, v0.2d, v2.2d
               	add	x5, x0, x3
               	str	q3, [x5]
               	add	v0.2d, v0.2d, v1.2d
               	add	x3, x3, #0x10
               	cmp	x3, x4
               	b.ne	<addr>
               	cmp	x2, x1
               	b.ge	<addr>
               	add	x3, x2, #0xa
               	str	x3, [x0, x2, lsl #3]
               	add	x2, x2, #0x1
               	cmp	x2, x1
               	b.lt	<addr>
               	ret

<sum>:
               	mov	x3, x0
               	mov	x0, #0x0                // =0
               	cmp	x1, #0x4
               	b.lt	<addr>
               	and	x0, x1, #0xfffffffffffffffe
               	lsl	x4, x0, #3
               	mov	x2, #0x0                // =0
               	movi	v0.2d, #0000000000000000
               	add	x5, x3, x2
               	ldr	q1, [x5]
               	add	v0.2d, v0.2d, v1.2d
               	add	x2, x2, #0x10
               	cmp	x2, x4
               	b.ne	<addr>
               	ext	v1.16b, v0.16b, v0.16b, #0x8
               	add	v0.2d, v0.2d, v1.2d
               	mov	x2, v0.d[0]
               	cmp	x0, x1
               	b.ge	<addr>
               	ldr	x4, [x3, x0, lsl #3]
               	add	x2, x2, x4
               	add	x0, x0, #0x1
               	cmp	x0, x1
               	b.lt	<addr>
               	mov	x0, x2
               	ret
               	mov	x2, x0
               	b	<addr>

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x40
               	mov	x0, sp
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldr	x16, [x1]
               	str	x16, [x0]
               	bl	<addr>
               	ldrsw	x0, [sp, #0x4]
               	cmp	w0, #0x2a
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, sp, #0x8
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldr	x16, [x1]
               	str	x16, [x0]
               	bl	<addr>
               	ldrsw	x0, [sp, #0xc]
               	cmp	w0, #0x2a
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, sp, #0x10
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldr	x16, [x1]
               	str	x16, [x0]
               	mov	x1, #0x7                // =7
               	str	w1, [sp, #0x14]
               	bl	<addr>
               	cmp	w0, #0x7
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, sp, #0x28
               	stp	xzr, xzr, [x0]
               	str	xzr, [x0, #0x10]
               	mov	x1, #0x3                // =3
               	bl	<addr>
               	ldr	x0, [sp, #0x28]
               	cmp	x0, #0xa
               	b.ne	<addr>
               	ldr	x0, [sp, #0x38]
               	cmp	x0, #0xc
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, sp, #0x18
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	mov	x1, #0x9                // =9
               	str	x1, [sp, #0x18]
               	mov	x1, #0x2                // =2
               	bl	<addr>
               	cmp	x0, #0xf
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
