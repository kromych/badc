
vla_array_type.aarch64:	file format elf64-littleaarch64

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

<one_dim>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	sxtw	x0, w0
               	lsl	x7, x0, #2
               	add	x17, x7, #0xf
               	and	x17, x17, #0xfffffffffffffff0
               	mov	x3, sp
               	sub	x3, x3, x17
               	lsr	x17, x17, #12
               	cbz	x17, <addr>
               	sub	sp, sp, #0x1, lsl #12   // =0x1000
               	str	xzr, [sp]
               	subs	x17, x17, #0x1
               	b.ne	<addr>
               	mov	sp, x3
               	mov	x1, #0x0                // =0
               	mov	x4, #0xa                // =10
               	cmp	x0, #0x8
               	b.lt	<addr>
               	and	x1, x0, #0xfffffffffffffffc
               	lsl	x5, x1, #2
               	mov	x2, #0x0                // =0
               	mov	x16, #0x100000000       // =4294967296
               	dup	v0.2d, x16
               	mov	x6, #0x2                // =2
               	movk	x6, #0x3, lsl #32
               	mov	v0.d[1], x6
               	movi	v1.4s, #0x4
               	movi	v2.4s, #0xa
               	mul	v3.4s, v0.4s, v2.4s
               	add	x6, x3, x2
               	str	q3, [x6]
               	add	v0.4s, v0.4s, v1.4s
               	add	x2, x2, #0x10
               	cmp	x2, x5
               	b.ne	<addr>
               	cmp	w1, w0
               	b.ge	<addr>
               	mul	x2, x1, x4
               	str	w2, [x3, x1, lsl #2]
               	add	x1, x1, #0x1
               	cmp	w1, w0
               	b.lt	<addr>
               	lsl	x1, x0, #2
               	cmp	x7, x1
               	b.ne	<addr>
               	ldrsw	x1, [x3, #0x4]
               	cmp	w1, #0xa
               	b.ne	<addr>
               	ldrsw	x1, [x3, #0x8]
               	cmp	w1, #0x14
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	mov	sp, x29
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x2, x3, x7
               	sub	x1, x2, x3
               	cmp	x1, x7
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	mov	sp, x29
               	ldp	x29, x30, [sp], #0x10
               	ret
               	sdiv	x1, x1, x7
               	cmp	x1, #0x1
               	b.ne	<addr>
               	ldrsw	x1, [x3, #0xc]
               	cmp	w1, #0x1e
               	b.ne	<addr>
               	sub	x1, x2, x7
               	cmp	x1, x3
               	b.eq	<addr>
               	mov	x0, #0x7                // =7
               	mov	sp, x29
               	ldp	x29, x30, [sp], #0x10
               	ret
               	lsl	x2, x7, #1
               	add	x1, x1, x2
               	sub	x1, x1, x2
               	cmp	x1, x3
               	b.ne	<addr>
               	add	x2, x1, #0x4
               	add	x3, x3, #0x4
               	cmp	x2, x3
               	b.ne	<addr>
               	sub	x0, x0, #0x1
               	sxtw	x0, w0
               	ldrsw	x1, [x1, x0, lsl #2]
               	mov	x17, #0xa               // =10
               	mul	x0, x0, x17
               	cmp	w1, w0
               	b.eq	<addr>
               	mov	x0, #0x9                // =9
               	mov	sp, x29
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	mov	sp, x29
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x8                // =8
               	mov	sp, x29
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x5                // =5
               	mov	sp, x29
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x4                // =4
               	mov	sp, x29
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	mov	sp, x29
               	ldp	x29, x30, [sp], #0x10
               	ret

<two_dim>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	sxtw	x0, w0
               	mov	x17, #0xc               // =12
               	mul	x10, x0, x17
               	add	x17, x10, #0xf
               	and	x17, x17, #0xfffffffffffffff0
               	mov	x6, sp
               	sub	x6, x6, x17
               	lsr	x17, x17, #12
               	cbz	x17, <addr>
               	sub	sp, sp, #0x1, lsl #12   // =0x1000
               	str	xzr, [sp]
               	subs	x17, x17, #0x1
               	b.ne	<addr>
               	mov	sp, x6
               	mov	x17, #0xc               // =12
               	mul	x11, x0, x17
               	add	x17, x11, #0xf
               	and	x17, x17, #0xfffffffffffffff0
               	mov	x7, sp
               	sub	x7, x7, x17
               	lsr	x17, x17, #12
               	cbz	x17, <addr>
               	sub	sp, sp, #0x1, lsl #12   // =0x1000
               	str	xzr, [sp]
               	subs	x17, x17, #0x1
               	b.ne	<addr>
               	mov	sp, x7
               	mov	x1, #0x0                // =0
               	mov	x8, #0xc                // =12
               	cmp	w1, w0
               	b.ge	<addr>
               	mul	x4, x1, x8
               	add	x3, x6, x4
               	add	x2, x1, x1, lsl #1
               	str	w2, [x3]
               	add	x4, x7, x4
               	add	x5, x2, #0x64
               	str	w5, [x4]
               	add	x9, x2, #0x1
               	str	w9, [x3, #0x4]
               	add	x9, x5, #0x1
               	str	w9, [x4, #0x4]
               	add	x2, x2, #0x2
               	str	w2, [x3, #0x8]
               	add	x2, x5, #0x2
               	str	w2, [x4, #0x8]
               	add	x1, x1, #0x1
               	cmp	w1, w0
               	b.lt	<addr>
               	add	x1, x0, x0, lsl #1
               	sxtw	x1, w1
               	lsl	x1, x1, #2
               	cmp	x10, x1
               	b.ne	<addr>
               	cmp	x11, x10
               	b.eq	<addr>
               	mov	x0, #0xb                // =11
               	mov	sp, x29
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrsw	x1, [x6, #0x14]
               	cmp	w1, #0x5
               	b.ne	<addr>
               	ldrsw	x1, [x7, #0x14]
               	cmp	w1, #0x69
               	b.eq	<addr>
               	mov	x0, #0xc                // =12
               	mov	sp, x29
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x1, x6, #0x14
               	sub	x1, x1, x6
               	cmp	x1, #0x14
               	b.eq	<addr>
               	mov	x0, #0xe                // =14
               	mov	sp, x29
               	ldp	x29, x30, [sp], #0x10
               	ret
               	sub	x1, x0, #0x1
               	sxtw	x1, w1
               	mov	x17, #0xc               // =12
               	mul	x2, x1, x17
               	add	x3, x6, x2
               	ldrsw	x3, [x3]
               	add	x1, x1, x1, lsl #1
               	cmp	w3, w1
               	b.eq	<addr>
               	mov	x0, #0xf                // =15
               	mov	sp, x29
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x3, x6, #0xc
               	sub	x3, x3, x6
               	cmp	x3, #0xc
               	b.eq	<addr>
               	mov	x0, #0x10               // =16
               	mov	sp, x29
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x2, x7, x2
               	ldrsw	x2, [x2, #0x8]
               	add	x1, x1, #0x64
               	add	x1, x1, #0x2
               	cmp	w2, w1
               	b.ne	<addr>
               	lsl	x3, x0, #3
               	add	x17, x3, #0xf
               	and	x17, x17, #0xfffffffffffffff0
               	mov	x2, sp
               	sub	x2, x2, x17
               	lsr	x17, x17, #12
               	cbz	x17, <addr>
               	sub	sp, sp, #0x1, lsl #12   // =0x1000
               	str	xzr, [sp]
               	subs	x17, x17, #0x1
               	b.ne	<addr>
               	mov	sp, x2
               	mov	x1, #0x0                // =0
               	mov	x4, #0xc                // =12
               	cmp	w1, w0
               	b.ge	<addr>
               	mul	x5, x1, x4
               	add	x5, x7, x5
               	str	x5, [x2, x1, lsl #3]
               	add	x1, x1, #0x1
               	cmp	w1, w0
               	b.lt	<addr>
               	lsl	x1, x0, #3
               	cmp	x3, x1
               	b.ne	<addr>
               	sub	x0, x0, #0x1
               	sxtw	x0, w0
               	ldr	x1, [x2, x0, lsl #3]
               	ldrsw	x1, [x1, #0x8]
               	add	x0, x0, x0, lsl #1
               	add	x0, x0, #0x64
               	add	x0, x0, #0x2
               	cmp	w1, w0
               	b.eq	<addr>
               	mov	x0, #0x12               // =18
               	mov	sp, x29
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	mov	sp, x29
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x11               // =17
               	mov	sp, x29
               	ldp	x29, x30, [sp], #0x10
               	ret

<main>:
               	str	x20, [sp, #-0x20]!
               	stp	x29, x30, [sp, #0x10]
               	add	x29, sp, #0x10
               	mov	x20, x0
               	add	x0, x20, #0x4
               	bl	<addr>
               	cbz	w0, <addr>
               	ldp	x29, x30, [sp, #0x10]
               	ldr	x20, [sp], #0x20
               	ret
               	add	x0, x20, #0x2
               	ldp	x29, x30, [sp, #0x10]
               	ldr	x20, [sp], #0x20
               	b	<addr>
