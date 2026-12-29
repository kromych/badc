
trivial_auto_var_init.aarch64:	file format elf64-littleaarch64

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

<dirty>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x1, lsl #12   // =0x1000
               	str	xzr, [sp]
               	sub	sp, sp, #0x1, lsl #12   // =0x1000
               	str	xzr, [sp]
               	mov	x1, sp
               	add	x2, x1, #0x2, lsl #12   // =0x2000
               	mov	x0, x1
               	cmp	x0, x2
               	b.hs	<addr>
               	str	xzr, [x0]
               	add	x0, x0, #0x8
               	cmp	x0, x2
               	b.lo	<addr>
               	mov	x0, #0x0                // =0
               	add	x2, x1, x0
               	mov	x3, #0xaa               // =170
               	strb	w3, [x2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x2, lsl #12       // =0x2000
               	b.lo	<addr>
               	add	sp, sp, #0x2, lsl #12   // =0x2000
               	ldp	x29, x30, [sp], #0x10
               	ret

<mismatches>:
               	mov	x3, x0
               	mov	x0, #0x0                // =0
               	mov	x2, x0
               	cmp	x2, x1
               	b.hs	<addr>
               	add	x4, x3, x2
               	ldrb	w4, [x4]
               	cmp	w4, #0x0
               	cinc	x0, x0, ne
               	add	x2, x2, #0x1
               	cmp	x2, x1
               	b.lo	<addr>
               	ret

<scalar_long_double>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	mov	x0, sp
               	stp	xzr, xzr, [x0]
               	mov	x1, #0x10               // =16
               	bl	<addr>
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<scalar_int128>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	mov	x0, sp
               	stp	xzr, xzr, [x0]
               	mov	x1, #0x10               // =16
               	bl	<addr>
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<array_bytes>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x20
               	mov	x0, sp
               	stp	xzr, xzr, [x0]
               	stp	xzr, xzr, [x0, #0x10]
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret

<struct_bytes>:
               	str	x20, [sp, #-0x30]!
               	stp	x29, x30, [sp, #0x20]
               	add	x29, sp, #0x20
               	add	x0, sp, #0x10
               	stp	xzr, xzr, [x0]
               	mov	x1, #0x1                // =1
               	bl	<addr>
               	mov	x20, x0
               	add	x0, sp, #0x10
               	add	x0, x0, #0x4
               	mov	x1, #0x4                // =4
               	bl	<addr>
               	add	x20, x20, x0
               	add	x0, sp, #0x10
               	add	x0, x0, #0x8
               	mov	x1, #0x8                // =8
               	bl	<addr>
               	add	x0, x20, x0
               	ldp	x29, x30, [sp, #0x20]
               	ldr	x20, [sp], #0x30
               	ret

<union_bytes>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	add	x0, sp, #0x8
               	str	xzr, [x0]
               	mov	x1, #0x8                // =8
               	bl	<addr>
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<big_array>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x1, lsl #12   // =0x1000
               	str	xzr, [sp]
               	mov	x0, sp
               	mov	x16, x0
               	mov	x17, #0x1000            // =4096
               	add	x17, x16, x17
               	stp	xzr, xzr, [x16, #0x10]
               	stp	xzr, xzr, [x16], #0x20
               	cmp	x16, x17
               	b.ne	<addr>
               	mov	x1, #0x1000             // =4096
               	bl	<addr>
               	add	sp, sp, #0x1, lsl #12   // =0x1000
               	ldp	x29, x30, [sp], #0x10
               	ret

<vla_bytes>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	mov	x6, #0x128              // =296
               	add	x17, x6, #0xf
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
               	add	x3, x2, #0x128
               	mov	x0, #0x0                // =0
               	sub	x1, x3, x2
               	cmp	x2, x3
               	csel	x1, x1, xzr, ls
               	lsr	x1, x1, #3
               	cmp	x1, #0x4
               	b.lo	<addr>
               	and	x0, x1, #0xfffffffffffffffe
               	lsl	x4, x0, #3
               	mov	x1, #0x0                // =0
               	movi	v0.2d, #0000000000000000
               	str	q0, [x2, x1]
               	add	x1, x1, #0x10
               	cmp	x1, x4
               	b.ne	<addr>
               	add	x1, x2, x0, lsl #3
               	cmp	x1, x3
               	b.hs	<addr>
               	str	xzr, [x1]
               	add	x0, x0, #0x1
               	add	x1, x2, x0, lsl #3
               	cmp	x1, x3
               	b.lo	<addr>
               	mov	x0, x2
               	mov	x1, x6
               	bl	<addr>
               	mov	sp, x29
               	ldp	x29, x30, [sp], #0x10
               	ret

<vla_odd>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	mov	x6, #0x5                // =5
               	add	x17, x6, #0xf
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
               	add	x3, x2, #0x8
               	mov	x0, #0x0                // =0
               	sub	x1, x3, x2
               	cmp	x2, x3
               	csel	x1, x1, xzr, ls
               	lsr	x1, x1, #3
               	cmp	x1, #0x4
               	b.lo	<addr>
               	and	x0, x1, #0xfffffffffffffffe
               	lsl	x4, x0, #3
               	mov	x1, #0x0                // =0
               	movi	v0.2d, #0000000000000000
               	str	q0, [x2, x1]
               	add	x1, x1, #0x10
               	cmp	x1, x4
               	b.ne	<addr>
               	add	x1, x2, x0, lsl #3
               	cmp	x1, x3
               	b.hs	<addr>
               	str	xzr, [x1]
               	add	x0, x0, #0x1
               	add	x1, x2, x0, lsl #3
               	cmp	x1, x3
               	b.lo	<addr>
               	mov	x0, x2
               	mov	x1, x6
               	bl	<addr>
               	mov	sp, x29
               	ldp	x29, x30, [sp], #0x10
               	ret

<main>:
               	str	x20, [sp, #-0x20]!
               	stp	x29, x30, [sp, #0x10]
               	add	x29, sp, #0x10
               	bl	<addr>
               	bl	<addr>
               	bl	<addr>
               	bl	<addr>
               	bl	<addr>
               	bl	<addr>
               	bl	<addr>
               	bl	<addr>
               	bl	<addr>
               	mov	x20, x0
               	bl	<addr>
               	bl	<addr>
               	add	x20, x20, x0
               	bl	<addr>
               	bl	<addr>
               	bl	<addr>
               	add	x20, x20, x0
               	bl	<addr>
               	bl	<addr>
               	add	x20, x20, x0
               	bl	<addr>
               	bl	<addr>
               	add	x20, x20, x0
               	bl	<addr>
               	bl	<addr>
               	add	x20, x20, x0
               	bl	<addr>
               	mov	x0, #0x25               // =37
               	bl	<addr>
               	add	x20, x20, x0
               	bl	<addr>
               	mov	x0, #0x5                // =5
               	bl	<addr>
               	add	x20, x20, x0
               	bl	<addr>
               	bl	<addr>
               	bl	<addr>
               	bl	<addr>
               	cmp	w20, #0x64
               	mov	x16, #0x64              // =100
               	csel	x0, x16, x20, gt
               	ldp	x29, x30, [sp, #0x10]
               	ldr	x20, [sp], #0x20
               	ret
