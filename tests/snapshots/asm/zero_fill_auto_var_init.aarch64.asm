
zero_fill_auto_var_init.aarch64:	file format elf64-littleaarch64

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

<uninit_64>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x40
               	mov	x1, sp
               	stp	xzr, xzr, [x1]
               	stp	xzr, xzr, [x1, #0x10]
               	stp	xzr, xzr, [x1, #0x20]
               	stp	xzr, xzr, [x1, #0x30]
               	and	x2, x0, #0x7
               	str	x0, [x1, x2, lsl #3]
               	ldr	x0, [sp]
               	ldr	x1, [sp, #0x38]
               	add	x0, x0, x1
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret

<uninit_256>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x100
               	mov	x1, sp
               	stp	xzr, xzr, [x1]
               	stp	xzr, xzr, [x1, #0x10]
               	stp	xzr, xzr, [x1, #0x20]
               	stp	xzr, xzr, [x1, #0x30]
               	stp	xzr, xzr, [x1, #0x40]
               	stp	xzr, xzr, [x1, #0x50]
               	stp	xzr, xzr, [x1, #0x60]
               	stp	xzr, xzr, [x1, #0x70]
               	stp	xzr, xzr, [x1, #0x80]
               	stp	xzr, xzr, [x1, #0x90]
               	stp	xzr, xzr, [x1, #0xa0]
               	stp	xzr, xzr, [x1, #0xb0]
               	stp	xzr, xzr, [x1, #0xc0]
               	stp	xzr, xzr, [x1, #0xd0]
               	stp	xzr, xzr, [x1, #0xe0]
               	stp	xzr, xzr, [x1, #0xf0]
               	and	x2, x0, #0x1f
               	str	x0, [x1, x2, lsl #3]
               	ldr	x0, [sp]
               	ldr	x1, [sp, #0xf8]
               	add	x0, x0, x1
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret

<uninit_264>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x110
               	add	x1, sp, #0x8
               	stp	xzr, xzr, [x1]
               	stp	xzr, xzr, [x1, #0x10]
               	stp	xzr, xzr, [x1, #0x20]
               	stp	xzr, xzr, [x1, #0x30]
               	stp	xzr, xzr, [x1, #0x40]
               	stp	xzr, xzr, [x1, #0x50]
               	stp	xzr, xzr, [x1, #0x60]
               	stp	xzr, xzr, [x1, #0x70]
               	stp	xzr, xzr, [x1, #0x80]
               	stp	xzr, xzr, [x1, #0x90]
               	stp	xzr, xzr, [x1, #0xa0]
               	stp	xzr, xzr, [x1, #0xb0]
               	stp	xzr, xzr, [x1, #0xc0]
               	stp	xzr, xzr, [x1, #0xd0]
               	stp	xzr, xzr, [x1, #0xe0]
               	stp	xzr, xzr, [x1, #0xf0]
               	str	xzr, [x1, #0x100]
               	mov	x2, #0x83e1             // =33761
               	movk	x2, #0x3e0f, lsl #16
               	movk	x2, #0xe0f8, lsl #32
               	movk	x2, #0xf83, lsl #48
               	umulh	x2, x0, x2
               	lsr	x2, x2, #1
               	add	x2, x2, x2, lsl #5
               	sub	x2, x0, x2
               	str	x0, [x1, x2, lsl #3]
               	ldr	x0, [sp, #0x8]
               	ldr	x1, [sp, #0x108]
               	add	x0, x0, x1
               	add	sp, sp, #0x110
               	ldp	x29, x30, [sp], #0x10
               	ret

<uninit_4k>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x1, lsl #12   // =0x1000
               	str	xzr, [sp]
               	mov	x1, sp
               	mov	x16, x1
               	mov	x17, #0x1000            // =4096
               	add	x17, x16, x17
               	stp	xzr, xzr, [x16, #0x10]
               	stp	xzr, xzr, [x16], #0x20
               	cmp	x16, x17
               	b.ne	<addr>
               	and	x2, x0, #0x1ff
               	str	x0, [x1, x2, lsl #3]
               	ldr	x0, [sp]
               	ldr	x1, [sp, #0xff8]
               	add	x0, x0, x1
               	add	sp, sp, #0x1, lsl #12   // =0x1000
               	ldp	x29, x30, [sp], #0x10
               	ret

<uninit_64k>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	mov	x16, #0x10              // =16
               	sub	sp, sp, #0x1, lsl #12   // =0x1000
               	str	xzr, [sp]
               	subs	x16, x16, #0x1
               	b.ne	<addr>
               	mov	x1, sp
               	mov	x16, x1
               	mov	x17, #0x10000           // =65536
               	add	x17, x16, x17
               	stp	xzr, xzr, [x16, #0x10]
               	stp	xzr, xzr, [x16], #0x20
               	cmp	x16, x17
               	b.ne	<addr>
               	and	x2, x0, #0x1fff
               	str	x0, [x1, x2, lsl #3]
               	ldr	x0, [sp]
               	mov	x17, #0xfff8            // =65528
               	add	x1, x1, x17
               	ldr	x1, [x1]
               	add	x0, x0, x1
               	add	sp, sp, #0x10, lsl #12  // =0x10000
               	ldp	x29, x30, [sp], #0x10
               	ret

<uninit_vla>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	lsl	x2, x0, #3
               	add	x17, x2, #0xf
               	and	x17, x17, #0xfffffffffffffff0
               	mov	x4, sp
               	sub	x4, x4, x17
               	lsr	x17, x17, #12
               	cbz	x17, <addr>
               	sub	sp, sp, #0x1, lsl #12   // =0x1000
               	str	xzr, [sp]
               	subs	x17, x17, #0x1
               	b.ne	<addr>
               	mov	sp, x4
               	add	x2, x2, #0x7
               	and	x2, x2, #0xfffffffffffffff8
               	add	x5, x4, x2
               	mov	x2, #0x0                // =0
               	sub	x3, x5, x4
               	cmp	x4, x5
               	csel	x3, x3, xzr, ls
               	lsr	x3, x3, #3
               	cmp	x3, #0x4
               	b.lo	<addr>
               	and	x2, x3, #0xfffffffffffffffe
               	lsl	x6, x2, #3
               	mov	x3, #0x0                // =0
               	movi	v0.2d, #0000000000000000
               	str	q0, [x4, x3]
               	add	x3, x3, #0x10
               	cmp	x3, x6
               	b.ne	<addr>
               	add	x3, x4, x2, lsl #3
               	cmp	x3, x5
               	b.hs	<addr>
               	str	xzr, [x3]
               	add	x2, x2, #0x1
               	add	x3, x4, x2, lsl #3
               	cmp	x3, x5
               	b.lo	<addr>
               	udiv	x17, x1, x0
               	msub	x2, x17, x0, x1
               	str	x1, [x4, x2, lsl #3]
               	ldr	x1, [x4]
               	sub	x0, x0, #0x1
               	ldr	x0, [x4, x0, lsl #3]
               	add	x0, x1, x0
               	mov	sp, x29
               	ldp	x29, x30, [sp], #0x10
               	ret

<main>:
               	mov	x0, #0x0                // =0
               	ret
