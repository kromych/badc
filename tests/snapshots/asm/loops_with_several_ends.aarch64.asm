
loops_with_several_ends.aarch64:	file format elf64-littleaarch64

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

<add_checked>:
               	mov	x4, x0
               	mov	x0, #0x0                // =0
               	cmp	x2, #0x4
               	cset	x6, hs
               	cmp	x3, x2
               	csel	x5, x3, x2, lo
               	cmp	x5, #0x4
               	cset	x7, hs
               	and	x6, x6, x7
               	cbz	x6, <addr>
               	and	x6, x5, #0xfffffffffffffffc
               	lsl	x8, x6, #3
               	add	x5, x4, x8
               	add	x7, x1, x8
               	cmp	x5, x1
               	cset	x5, ls
               	cmp	x7, x4
               	cset	x7, ls
               	orr	x5, x5, x7
               	cbz	x5, <addr>
               	mov	x5, #0x0                // =0
               	add	x0, x4, x5
               	ldp	q0, q1, [x0]
               	add	x7, x1, x5
               	ldp	q2, q3, [x7]
               	fadd	v0.2d, v0.2d, v2.2d
               	fadd	v1.2d, v1.2d, v3.2d
               	stp	q0, q1, [x0]
               	add	x5, x5, #0x20
               	cmp	x5, x8
               	b.ne	<addr>
               	mov	x0, x6
               	cmp	x0, x2
               	b.hs	<addr>
               	cmp	x0, x3
               	b.hs	<addr>
               	ldr	d0, [x4, x0, lsl #3]
               	ldr	d1, [x1, x0, lsl #3]
               	fadd	d0, d0, d1
               	str	d0, [x4, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	x0, x2
               	b.lo	<addr>
               	ret

<scale_through>:
               	mov	x4, x0
               	mov	x0, #0x0                // =0
               	cmp	x1, #0x4
               	cset	x5, hs
               	cmp	x2, x1
               	csel	x3, x2, x1, lo
               	cmp	x3, #0x4
               	cset	x6, hs
               	fmov	d1, #3.00000000
               	and	x5, x5, x6
               	cbz	x5, <addr>
               	and	x0, x3, #0xfffffffffffffffc
               	lsl	x6, x0, #3
               	mov	x3, #0x0                // =0
               	fmov	d0, #3.00000000
               	add	x5, x4, x3
               	ldp	q2, q3, [x5]
               	fmul	v2.2d, v2.2d, v0.d[0]
               	fmul	v3.2d, v3.2d, v0.d[0]
               	stp	q2, q3, [x5]
               	add	x3, x3, #0x20
               	cmp	x3, x6
               	b.ne	<addr>
               	cmp	x0, x1
               	b.hs	<addr>
               	ldr	d0, [x4, x0, lsl #3]
               	fmul	d0, d0, d1
               	str	d0, [x4, x0, lsl #3]
               	cmp	x0, x2
               	b.eq	<addr>
               	add	x0, x0, #0x1
               	cmp	x0, x1
               	b.lo	<addr>
               	ret

<neighbors>:
               	mov	x6, x0
               	cmp	x2, x3
               	cset	x5, lo
               	sub	x0, x3, x2
               	cmp	x0, #0x4
               	cset	x7, hs
               	and	x7, x5, x7
               	sub	x5, x2, #0x1
               	sub	x8, x4, x5
               	cmp	x5, x4
               	csel	x5, x8, xzr, ls
               	cmp	x5, x0
               	csel	x0, x5, x0, lo
               	add	x5, x2, #0x1
               	sub	x8, x4, x5
               	cmp	x5, x4
               	csel	x5, x8, xzr, ls
               	cmp	x5, x0
               	csel	x0, x5, x0, lo
               	cmp	x0, #0x4
               	cset	x5, hs
               	and	x5, x7, x5
               	cbz	x5, <addr>
               	and	x8, x0, #0xfffffffffffffffc
               	lsl	x0, x8, #3
               	lsl	x5, x2, #3
               	add	x7, x1, x5
               	sub	x9, x7, #0x8
               	add	x7, x1, x5
               	add	x10, x7, #0x8
               	add	x7, x6, x5
               	add	x5, x7, x0
               	add	x11, x9, x0
               	cmp	x5, x9
               	cset	x5, ls
               	cmp	x11, x7
               	cset	x11, ls
               	orr	x5, x5, x11
               	add	x11, x7, x0
               	add	x12, x10, x0
               	cmp	x11, x10
               	cset	x11, ls
               	cmp	x12, x7
               	cset	x12, ls
               	orr	x11, x11, x12
               	and	x5, x5, x11
               	cbz	x5, <addr>
               	add	x2, x2, x8
               	mov	x5, #0x0                // =0
               	add	x8, x9, x5
               	ldp	q0, q1, [x8]
               	add	x8, x10, x5
               	ldp	q2, q3, [x8]
               	fsub	v0.2d, v0.2d, v2.2d
               	fsub	v1.2d, v1.2d, v3.2d
               	add	x8, x7, x5
               	stp	q0, q1, [x8]
               	add	x5, x5, #0x20
               	cmp	x5, x0
               	b.ne	<addr>
               	cmp	x2, x3
               	b.hs	<addr>
               	sub	x5, x2, #0x1
               	cmp	x5, x4
               	b.hs	<addr>
               	add	x0, x2, #0x1
               	cmp	x0, x4
               	b.hs	<addr>
               	ldr	d0, [x1, x5, lsl #3]
               	ldr	d1, [x1, x0, lsl #3]
               	fsub	d0, d0, d1
               	str	d0, [x6, x2, lsl #3]
               	mov	x2, x0
               	cmp	x2, x3
               	b.lo	<addr>
               	mov	x0, #0x1388             // =5000
               	ret
               	add	x0, x2, #0x3e8
               	ret
               	mov	x0, x2
               	ret

<signed_ends>:
               	mov	x5, x0
               	cmp	x1, x2
               	cset	x4, lt
               	sub	x0, x2, x1
               	cmp	x0, #0x4
               	cset	x6, hs
               	and	x6, x4, x6
               	sub	x4, x3, x1
               	cmp	x1, x3
               	csel	x4, x4, xzr, le
               	cmp	x4, x0
               	csel	x0, x4, x0, lo
               	cmp	x0, #0x4
               	cset	x4, hs
               	and	x4, x6, x4
               	cbz	x4, <addr>
               	and	x0, x0, #0xfffffffffffffffe
               	lsl	x7, x0, #3
               	add	x0, x1, x0
               	mov	x4, #0x0                // =0
               	mov	x16, #0x5               // =5
               	dup	v0.2d, x16
               	add	x6, x5, x4
               	ldr	q1, [x6]
               	add	v1.2d, v1.2d, v0.2d
               	str	q1, [x6]
               	add	x4, x4, #0x10
               	cmp	x4, x7
               	b.ne	<addr>
               	cmp	x0, x2
               	b.ge	<addr>
               	cmp	x0, x3
               	b.ge	<addr>
               	sub	x4, x0, x1
               	ldr	x6, [x5, x4, lsl #3]
               	add	x6, x6, #0x5
               	str	x6, [x5, x4, lsl #3]
               	add	x0, x0, #0x1
               	cmp	x0, x2
               	b.lt	<addr>
               	ret
               	mov	x0, x1
               	b	<addr>

<sum_checked>:
               	mov	x4, #0x1                // =1
               	mov	x3, #0x0                // =0
               	cmp	x1, #0x8
               	cset	x6, hs
               	cmp	x2, x1
               	csel	x5, x2, x1, lo
               	cmp	x5, #0x8
               	cset	x7, hs
               	and	x6, x6, x7
               	cbz	x6, <addr>
               	and	x3, x5, #0xfffffffffffffffc
               	lsl	x5, x3, #2
               	mov	x4, #0x0                // =0
               	movi	v0.2d, #0000000000000000
               	ldr	q1, [x0, x4]
               	add	v0.4s, v0.4s, v1.4s
               	add	x4, x4, #0x10
               	cmp	x4, x5
               	b.ne	<addr>
               	addv	s0, v0.4s
               	smov	x4, v0.s[0]
               	add	x4, x4, #0x1
               	cmp	x3, x1
               	b.hs	<addr>
               	cmp	x3, x2
               	b.hs	<addr>
               	ldr	w5, [x0, x3, lsl #2]
               	add	x4, x4, x5
               	add	x3, x3, #0x1
               	cmp	x3, x1
               	b.lo	<addr>
               	mov	w0, w4
               	add	x0, x0, x3, lsl #32
               	ret

<sum_words>:
               	mov	x3, x0
               	mov	x0, #0x0                // =0
               	ubfx	x4, x1, #0, #61
               	mov	x1, #0x0                // =0
               	cmp	x4, #0x4
               	b.lo	<addr>
               	and	x1, x4, #0xfffffffffffffffe
               	lsl	x0, x1, #3
               	mov	x2, #0x0                // =0
               	movi	v0.2d, #0000000000000000
               	ldr	q1, [x3, x2]
               	add	v0.2d, v0.2d, v1.2d
               	add	x2, x2, #0x10
               	cmp	x2, x0
               	b.ne	<addr>
               	ext	v1.16b, v0.16b, v0.16b, #0x8
               	add	v0.2d, v0.2d, v1.2d
               	mov	x0, v0.d[0]
               	add	x2, x3, x1, lsl #3
               	cmp	x1, x4
               	b.hs	<addr>
               	ldr	x2, [x2]
               	add	x0, x0, x2
               	add	x1, x1, #0x1
               	add	x2, x3, x1, lsl #3
               	cmp	x1, x4
               	b.lo	<addr>
               	ret

<zipped>:
               	ubfx	x5, x2, #0, #61
               	ubfx	x6, x3, #0, #61
               	mov	x2, #0x0                // =0
               	cmp	x5, #0x4
               	cset	x4, hs
               	cmp	x6, x5
               	csel	x3, x6, x5, lo
               	cmp	x3, #0x4
               	cset	x7, hs
               	and	x4, x4, x7
               	cbz	x4, <addr>
               	and	x3, x3, #0xfffffffffffffffc
               	lsl	x8, x3, #3
               	add	x4, x0, x8
               	add	x7, x1, x8
               	cmp	x4, x1
               	cset	x4, ls
               	cmp	x7, x0
               	cset	x7, ls
               	orr	x4, x4, x7
               	cbz	x4, <addr>
               	mov	x2, #0x0                // =0
               	add	x4, x0, x2
               	ldp	q0, q1, [x4]
               	add	x7, x1, x2
               	ldp	q2, q3, [x7]
               	fadd	v0.2d, v0.2d, v2.2d
               	fadd	v1.2d, v1.2d, v3.2d
               	stp	q0, q1, [x4]
               	add	x2, x2, #0x20
               	cmp	x2, x8
               	b.ne	<addr>
               	mov	x2, x3
               	lsl	x4, x2, #3
               	add	x3, x0, x4
               	add	x4, x1, x4
               	cmp	x2, x5
               	b.hs	<addr>
               	cmp	x2, x6
               	b.hs	<addr>
               	ldr	d0, [x3]
               	ldr	d1, [x4]
               	fadd	d0, d0, d1
               	str	d0, [x3]
               	add	x2, x2, #0x1
               	lsl	x4, x2, #3
               	add	x3, x0, x4
               	add	x4, x1, x4
               	cmp	x2, x5
               	b.lo	<addr>
               	sub	x0, x3, x0
               	asr	x0, x0, #3
               	ret

<to_fixed_end>:
               	mov	x1, #0x0                // =0
               	fmov	d0, #1.00000000
               	dup	v0.2d, v0.d[0]
               	add	x2, x0, x1
               	ldp	q1, q2, [x2]
               	fadd	v1.2d, v1.2d, v0.2d
               	fadd	v2.2d, v2.2d, v0.2d
               	stp	q1, q2, [x2]
               	add	x1, x1, #0x20
               	cmp	x1, #0x180
               	b.ne	<addr>
               	add	x0, x0, #0x180
               	ret

<main>:
               	stp	x20, x21, [sp, #-0x70]!
               	stp	x22, x23, [sp, #0x10]
               	stp	x24, x25, [sp, #0x20]
               	stp	x26, x27, [sp, #0x30]
               	str	x28, [sp, #0x40]
               	stp	x29, x30, [sp, #0x60]
               	add	x29, sp, #0x60
               	mov	x25, #0x0               // =0
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x0, x0, #0x8
               	sub	x26, x0, #0x8
               	add	x27, x0, #0x8
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x28, x0, #0x8
               	b	<addr>
               	add	x25, x25, #0x1
               	cmp	w25, #0x100
               	b.ge	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	lsr	x1, x25, #4
               	ldr	x20, [x0, x1, lsl #3]
               	and	x1, x25, #0xf
               	ldr	x21, [x0, x1, lsl #3]
               	cmp	x20, x21
               	csel	x22, x20, x21, lo
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	scvtf	d0, x0
               	fmov	d1, #0.50000000
               	fmul	d0, d0, d1
               	str	d0, [x2, x0, lsl #3]
               	str	d0, [x1, x0, lsl #3]
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x64               // =100
               	sub	x2, x2, x0
               	scvtf	d0, x2
               	str	d0, [x1, x0, lsl #3]
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	add	x1, x0, x0, lsl #1
               	str	x1, [x3, x0, lsl #3]
               	str	x1, [x2, x0, lsl #3]
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x17, #0x4d              // =77
               	mul	x2, x0, x17
               	mov	x17, #0xf0000000        // =4026531840
               	add	x2, x2, x17
               	str	w2, [x1, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x50
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	cmp	x22, #0x4
               	b.lo	<addr>
               	and	x0, x22, #0xfffffffffffffffc
               	lsl	x4, x0, #3
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	adrp	x6, <page>
               	add	x6, x6, <lo12>
               	mov	x1, #0x0                // =0
               	add	x2, x5, x1
               	ldp	q0, q1, [x2]
               	add	x3, x6, x1
               	ldp	q2, q3, [x3]
               	fadd	v0.2d, v0.2d, v2.2d
               	fadd	v1.2d, v1.2d, v3.2d
               	stp	q0, q1, [x2]
               	add	x1, x1, #0x20
               	cmp	x1, x4
               	b.ne	<addr>
               	cmp	x0, x22
               	b.hs	<addr>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldr	d0, [x1, x0, lsl #3]
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	ldr	d1, [x2, x0, lsl #3]
               	fadd	d0, d0, d1
               	str	d0, [x1, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	x0, x22
               	b.lo	<addr>
               	mov	x2, x20
               	mov	x3, x21
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	mov	x23, x0
               	cmp	x23, x22
               	b.ne	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x280              // =640
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x280              // =640
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	mov	x0, #0x0                // =0
               	cmp	x22, #0x4
               	b.lo	<addr>
               	and	x0, x22, #0xfffffffffffffffc
               	lsl	x4, x0, #3
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	adrp	x6, <page>
               	add	x6, x6, <lo12>
               	mov	x1, #0x0                // =0
               	add	x2, x5, x1
               	ldp	q0, q1, [x2]
               	add	x3, x6, x1
               	ldp	q2, q3, [x3]
               	fadd	v0.2d, v0.2d, v2.2d
               	fadd	v1.2d, v1.2d, v3.2d
               	stp	q0, q1, [x2]
               	add	x1, x1, #0x20
               	cmp	x1, x4
               	b.ne	<addr>
               	cmp	x0, x22
               	b.hs	<addr>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldr	d0, [x1, x0, lsl #3]
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	ldr	d1, [x2, x0, lsl #3]
               	fadd	d0, d0, d1
               	str	d0, [x1, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	x0, x22
               	b.lo	<addr>
               	mov	x2, x20
               	mov	x3, x21
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	mov	x23, x0
               	cmp	x23, x22
               	b.ne	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x280              // =640
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x280              // =640
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	mov	x0, #0x0                // =0
               	cmp	x20, #0x4
               	cset	x2, hs
               	add	x1, x21, #0x1
               	cmn	x21, #0x1
               	csel	x1, x1, xzr, hs
               	cmp	x1, x20
               	csel	x1, x1, x20, lo
               	cmp	x1, #0x4
               	cset	x3, hs
               	and	x2, x2, x3
               	cbz	x2, <addr>
               	and	x0, x1, #0xfffffffffffffffc
               	lsl	x3, x0, #3
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x1, #0x0                // =0
               	fmov	d0, #3.00000000
               	add	x2, x4, x1
               	ldp	q1, q2, [x2]
               	fmul	v1.2d, v1.2d, v0.d[0]
               	fmul	v2.2d, v2.2d, v0.d[0]
               	stp	q1, q2, [x2]
               	add	x1, x1, #0x20
               	cmp	x1, x3
               	b.ne	<addr>
               	cmp	x0, x20
               	b.hs	<addr>
               	cmp	x0, x21
               	b.hi	<addr>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldr	d0, [x1, x0, lsl #3]
               	fmov	d1, #3.00000000
               	fmul	d0, d0, d1
               	str	d0, [x1, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	x0, x20
               	b.lo	<addr>
               	mov	x1, x20
               	mov	x2, x21
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x23, x0
               	cmp	x23, x22
               	b.ne	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x280              // =640
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x280              // =640
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	mov	x23, #0x1388            // =5000
               	mov	x0, #0x1                // =1
               	cmp	x20, #0x1
               	cset	x2, hi
               	sub	x1, x20, #0x1
               	cmp	x1, #0x4
               	cset	x3, hs
               	and	x3, x2, x3
               	cmp	x21, x1
               	csel	x1, x21, x1, lo
               	sub	x2, x21, #0x2
               	cmp	x21, #0x2
               	csel	x2, x2, xzr, hs
               	cmp	x2, x1
               	csel	x1, x2, x1, lo
               	cmp	x1, #0x4
               	cset	x2, hs
               	and	x2, x3, x2
               	cbz	x2, <addr>
               	and	x0, x1, #0xfffffffffffffffc
               	lsl	x3, x0, #3
               	add	x0, x0, #0x1
               	mov	x1, #0x0                // =0
               	add	x2, x26, x1
               	ldp	q0, q1, [x2]
               	add	x2, x27, x1
               	ldp	q2, q3, [x2]
               	fsub	v0.2d, v0.2d, v2.2d
               	fsub	v1.2d, v1.2d, v3.2d
               	add	x2, x28, x1
               	stp	q0, q1, [x2]
               	add	x1, x1, #0x20
               	cmp	x1, x3
               	b.ne	<addr>
               	cmp	x0, x20
               	b.hs	<addr>
               	sub	x2, x0, #0x1
               	cmp	x2, x21
               	b.hs	<addr>
               	add	x1, x0, #0x1
               	cmp	x1, x21
               	b.hs	<addr>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	ldr	d0, [x3, x2, lsl #3]
               	ldr	d1, [x3, x1, lsl #3]
               	fsub	d0, d0, d1
               	str	d0, [x4, x0, lsl #3]
               	mov	x0, x1
               	cmp	x0, x20
               	b.lo	<addr>
               	mov	x3, x20
               	mov	x4, x21
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x1                // =1
               	bl	<addr>
               	mov	x24, x0
               	cmp	x24, x23
               	b.ne	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x280              // =640
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x280              // =640
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	mov	x3, x20
               	mov	x4, x21
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x0                // =0
               	bl	<addr>
               	mov	x23, x0
               	cmp	x20, #0x0
               	mov	x17, #0x1388            // =5000
               	csel	x24, xzr, x17, ne
               	cmp	x23, x24
               	b.ne	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x280              // =640
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x280              // =640
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	lsr	x3, x20, #1
               	neg	x23, x3
               	lsr	x24, x22, #1
               	cmp	x23, x24
               	cset	x1, lt
               	add	x0, x24, x3
               	cmp	x0, #0x4
               	cset	x2, hs
               	and	x1, x1, x2
               	cbz	x1, <addr>
               	and	x0, x0, #0xfffffffffffffffe
               	lsl	x4, x0, #3
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	add	x1, x1, x3, lsl #3
               	add	x5, x1, x23, lsl #3
               	sub	x0, x0, x3
               	mov	x1, #0x0                // =0
               	mov	x16, #0x5               // =5
               	dup	v0.2d, x16
               	add	x2, x5, x1
               	ldr	q1, [x2]
               	add	v1.2d, v1.2d, v0.2d
               	str	q1, [x2]
               	add	x1, x1, #0x10
               	cmp	x1, x4
               	b.ne	<addr>
               	cmp	x0, x24
               	b.ge	<addr>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	add	x2, x0, x3
               	ldr	x4, [x1, x2, lsl #3]
               	add	x4, x4, #0x5
               	str	x4, [x1, x2, lsl #3]
               	add	x0, x0, #0x1
               	cmp	x0, x24
               	b.lt	<addr>
               	lsr	x2, x20, #1
               	lsr	x3, x21, #1
               	mov	x1, x23
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x1, x0
               	cmp	x23, x24
               	csel	x23, x24, x23, lt
               	cmp	x1, x23
               	b.ne	<addr>
               	str	x1, [sp, #0x58]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x280              // =640
               	bl	<addr>
               	sxtw	x0, w0
               	ldr	x1, [sp, #0x58]
               	cbnz	x0, <addr>
               	str	x1, [sp, #0x58]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x280              // =640
               	bl	<addr>
               	sxtw	x0, w0
               	ldr	x1, [sp, #0x58]
               	cbnz	x0, <addr>
               	mov	x2, x20
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x3                // =3
               	mov	x3, #-0x8000000000000000 // =-9223372036854775808
               	bl	<addr>
               	mov	x23, x0
               	cmp	x23, #0x3
               	b.ne	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x280              // =640
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x280              // =640
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	mov	x23, #0x1               // =1
               	mov	x0, #0x0                // =0
               	cmp	x22, #0x8
               	b.lo	<addr>
               	and	x0, x22, #0xfffffffffffffffc
               	lsl	x2, x0, #2
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	mov	x1, #0x0                // =0
               	movi	v0.2d, #0000000000000000
               	ldr	q1, [x3, x1]
               	add	v0.4s, v0.4s, v1.4s
               	add	x1, x1, #0x10
               	cmp	x1, x2
               	b.ne	<addr>
               	addv	s0, v0.4s
               	smov	x1, v0.s[0]
               	add	x23, x1, #0x1
               	cmp	x0, x22
               	b.hs	<addr>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldr	w1, [x1, x0, lsl #2]
               	add	x23, x23, x1
               	add	x0, x0, #0x1
               	cmp	x0, x22
               	b.lo	<addr>
               	mov	x1, x20
               	mov	x2, x21
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x24, x0
               	mov	w0, w23
               	add	x22, x0, x22, lsl #32
               	cmp	x24, x22
               	b.ne	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x280              // =640
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x280              // =640
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	mov	x0, #0x0                // =0
               	cmp	x20, #0x4
               	b.lo	<addr>
               	and	x0, x20, #0xfffffffffffffffe
               	lsl	x2, x0, #3
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	mov	x1, #0x0                // =0
               	movi	v0.2d, #0000000000000000
               	ldr	q1, [x3, x1]
               	add	v0.2d, v0.2d, v1.2d
               	add	x1, x1, #0x10
               	cmp	x1, x2
               	b.ne	<addr>
               	ext	v1.16b, v0.16b, v0.16b, #0x8
               	add	v0.2d, v0.2d, v1.2d
               	mov	x21, v0.d[0]
               	cmp	x0, x20
               	b.hs	<addr>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldr	x1, [x1, x0, lsl #3]
               	add	x21, x21, x1
               	add	x0, x0, #0x1
               	cmp	x0, x20
               	b.lo	<addr>
               	mov	x1, x20
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x22, x0
               	cmp	x22, x21
               	b.ne	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x280              // =640
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x280              // =640
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	mov	x17, #-0x6000000000000000 // =-6917529027641081856
               	add	x1, x20, x17
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x22, x0
               	cmp	x22, x21
               	b.ne	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x280              // =640
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x280              // =640
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x2, x20
               	mov	x5, x21
               	mov	x4, x22
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x3, #0x1                // =1
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xde0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xde0]
               	b	<addr>
               	mov	x2, x20
               	mov	x5, x21
               	mov	x4, x22
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x3, #0x0                // =0
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xde0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xde0]
               	b	<addr>
               	mov	x21, x0
               	b	<addr>
               	mov	x2, x20
               	mov	x5, x22
               	mov	x4, x24
               	mov	x3, x21
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xde0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xde0]
               	b	<addr>
               	mov	x2, x20
               	mov	x4, x23
               	mov	x3, x21
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x5, #0x3                // =3
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xde0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xde0]
               	b	<addr>
               	mov	x2, x20
               	mov	x5, x23
               	mov	x4, x1
               	mov	x3, x21
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xde0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xde0]
               	b	<addr>
               	mov	x0, x23
               	b	<addr>
               	mov	x2, x20
               	mov	x5, x24
               	mov	x4, x23
               	mov	x3, x21
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xde0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xde0]
               	b	<addr>
               	mov	x2, x20
               	mov	x5, x23
               	mov	x4, x24
               	mov	x3, x21
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xde0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xde0]
               	b	<addr>
               	sub	x1, x0, #0x1
               	add	x2, x0, #0x3e8
               	cmp	x1, x21
               	csel	x23, x0, x2, hs
               	b	<addr>
               	mov	x2, x20
               	mov	x5, x22
               	mov	x4, x23
               	mov	x3, x21
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xde0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xde0]
               	b	<addr>
               	mov	x2, x20
               	mov	x5, x22
               	mov	x4, x23
               	mov	x3, x21
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xde0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xde0]
               	b	<addr>
               	mov	x2, x20
               	mov	x5, x22
               	mov	x4, x23
               	mov	x3, x21
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xde0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xde0]
               	b	<addr>
               	mov	x2, #0x4d               // =77
               	mov	x3, #0xf0000000         // =4026531840
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	adrp	x6, <page>
               	add	x6, x6, <lo12>
               	adrp	x7, <page>
               	add	x7, x7, <lo12>
               	adrp	x8, <page>
               	add	x8, x8, <lo12>
               	adrp	x9, <page>
               	add	x9, x9, <lo12>
               	fmov	d1, #0.50000000
               	mov	x0, #0x0                // =0
               	scvtf	d0, x0
               	fmul	d0, d0, d1
               	str	d0, [x6, x0, lsl #3]
               	str	d0, [x4, x0, lsl #3]
               	mov	x1, #0x64               // =100
               	sub	x1, x1, x0
               	scvtf	d0, x1
               	str	d0, [x5, x0, lsl #3]
               	add	x1, x0, x0, lsl #1
               	str	x1, [x8, x0, lsl #3]
               	str	x1, [x7, x0, lsl #3]
               	mul	x1, x0, x2
               	add	x1, x1, x3
               	str	w1, [x9, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x50
               	b.lt	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	mov	x0, #0x0                // =0
               	fmov	d0, #1.00000000
               	dup	v0.2d, v0.d[0]
               	add	x1, x2, x0
               	ldp	q1, q2, [x1]
               	fadd	v1.2d, v1.2d, v0.2d
               	fadd	v2.2d, v2.2d, v0.2d
               	stp	q1, q2, [x1]
               	add	x0, x0, #0x20
               	cmp	x0, #0x180
               	b.ne	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x1, x0
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	sub	x1, x1, x0
               	asr	x20, x1, #3
               	cmp	x20, #0x30
               	b.ne	<addr>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x280              // =640
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x280              // =640
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xde0]
               	cmp	w0, #0x0
               	cset	x0, ne
               	ldp	x29, x30, [sp, #0x60]
               	ldr	x28, [sp, #0x40]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x70
               	ret
               	mov	x4, x20
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0x0                // =0
               	mov	x3, #0x0                // =0
               	mov	x5, #0x30               // =48
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xde0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xde0]
               	b	<addr>
