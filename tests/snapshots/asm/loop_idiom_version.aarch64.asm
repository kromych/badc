
loop_idiom_version.aarch64:	file format elf64-littleaarch64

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

<blocked3>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x20
               	cmp	w2, #0x2
               	b.ls	<addr>
               	sub	x4, x0, x1
               	mov	w3, w2
               	mov	x17, #0xaaab            // =43691
               	movk	x17, #0xaaaa, lsl #16
               	mul	x3, x3, x17
               	lsr	x3, x3, #33
               	add	x3, x3, x3, lsl #1
               	cmp	x4, x3
               	b.lo	<addr>
               	str	x0, [sp, #0x18]
               	str	x1, [sp, #0x10]
               	str	x2, [sp, #0x8]
               	mov	x2, x3
               	bl	<addr>
               	mov	x3, x0
               	ldr	x0, [sp, #0x18]
               	ldr	x1, [sp, #0x10]
               	ldr	x2, [sp, #0x8]
               	mov	w3, w2
               	mov	x17, #0xaaab            // =43691
               	movk	x17, #0xaaaa, lsl #16
               	mul	x2, x3, x17
               	lsr	x2, x2, #33
               	add	x2, x2, x2, lsl #1
               	add	x0, x0, x2
               	add	x1, x1, x2
               	sub	x2, x3, x2
               	mov	x3, #0x0                // =0
               	sub	x4, x2, #0x20
               	mov	x17, #0xffdf            // =65503
               	movk	x17, #0x7fff, lsl #16
               	cmp	x4, x17
               	b.hi	<addr>
               	and	x4, x2, #0xffffffffffffffe0
               	add	x5, x0, x4
               	add	x6, x1, x4
               	cmp	x5, x1
               	cset	x5, ls
               	cmp	x6, x0
               	cset	x6, ls
               	orr	x5, x5, x6
               	cbz	x5, <addr>
               	mov	x3, #0x0                // =0
               	add	x5, x1, x3
               	ldp	q0, q1, [x5]
               	add	x5, x0, x3
               	stp	q0, q1, [x5]
               	add	x3, x3, #0x20
               	cmp	x3, x4
               	b.ne	<addr>
               	and	x2, x2, #0x1f
               	mov	x3, x4
               	add	x4, x0, x3
               	add	x5, x1, x3
               	cbz	w2, <addr>
               	ldrb	w5, [x5]
               	strb	w5, [x4]
               	sub	x2, x2, #0x1
               	add	x3, x3, #0x1
               	add	x4, x0, x3
               	add	x5, x1, x3
               	cbnz	w2, <addr>
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w3, [x1]
               	strb	w3, [x0]
               	ldrb	w3, [x1, #0x1]
               	strb	w3, [x0, #0x1]
               	ldrb	w3, [x1, #0x2]
               	strb	w3, [x0, #0x2]
               	add	x0, x0, #0x3
               	add	x1, x1, #0x3
               	sub	x2, x2, #0x3
               	cmp	w2, #0x2
               	b.hi	<addr>
               	b	<addr>

<main>:
               	stp	x20, x21, [sp, #-0xa0]!
               	stp	x22, x23, [sp, #0x10]
               	stp	x24, x25, [sp, #0x20]
               	stp	x26, x27, [sp, #0x30]
               	str	x28, [sp, #0x40]
               	stp	x29, x30, [sp, #0x90]
               	add	x29, sp, #0x90
               	mov	x16, #0x0               // =0
               	str	x16, [sp, #0x58]
               	mov	x1, x16
               	cmp	w1, #0x8
               	b.ge	<addr>
               	mov	x16, #0x0               // =0
               	str	x16, [sp, #0x50]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x25, x0, x1
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x27, x0, x1
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x24, x0, x1
               	ldr	x1, [sp, #0x50]
               	cmp	w1, #0x8
               	b.ge	<addr>
               	mov	x20, #0x0               // =0
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x28, x0, x1
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x23, x0, x1
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x26, x0, x1
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x22, x0, x1
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	mov	x1, #0x0                // =0
               	adrp	x16, <page>
               	ldr	q1, [x16]
               	movi	v4.16b, #0x10
               	movi	v3.16b, #0x1
               	add	v0.16b, v1.16b, v3.16b
               	str	q0, [x3, x1]
               	str	q0, [x2, x1]
               	add	v1.16b, v1.16b, v4.16b
               	add	x1, x1, #0x10
               	cmp	x1, #0x40
               	b.ne	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	x17, [sp, #0x58]
               	add	x0, x0, x17
               	mov	x1, x28
               	mov	x2, x20
               	bl	<addr>
               	str	wzr, [sp, #0x80]
               	b	<addr>
               	ldrsw	x1, [sp, #0x80]
               	ldrsw	x0, [sp, #0x80]
               	ldrb	w0, [x23, x0]
               	strb	w0, [x25, x1]
               	ldrsw	x0, [sp, #0x80]
               	add	x0, x0, #0x1
               	str	w0, [sp, #0x80]
               	ldrsw	x0, [sp, #0x80]
               	cmp	w0, w20
               	b.lt	<addr>
               	adrp	x21, <page>
               	add	x21, x21, <lo12>
               	mov	x1, x21
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x2, #0x40               // =64
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	mov	x1, #0x0                // =0
               	adrp	x16, <page>
               	ldr	q1, [x16]
               	movi	v4.16b, #0x10
               	movi	v3.16b, #0x1
               	add	v0.16b, v1.16b, v3.16b
               	str	q0, [x2, x1]
               	str	q0, [x21, x1]
               	add	v1.16b, v1.16b, v4.16b
               	add	x1, x1, #0x10
               	cmp	x1, #0x40
               	b.ne	<addr>
               	cbz	w20, <addr>
               	sub	x0, x27, x26
               	cmp	x0, x20
               	b.lo	<addr>
               	mov	x0, x27
               	mov	x2, x20
               	mov	x1, x26
               	bl	<addr>
               	str	wzr, [sp, #0x88]
               	b	<addr>
               	ldrsw	x1, [sp, #0x88]
               	ldrsw	x0, [sp, #0x88]
               	ldrb	w0, [x22, x0]
               	strb	w0, [x24, x1]
               	ldrsw	x0, [sp, #0x88]
               	add	x0, x0, #0x1
               	str	w0, [sp, #0x88]
               	ldrsw	x0, [sp, #0x88]
               	cmp	w0, w20
               	b.lt	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x40               // =64
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	b	<addr>
               	mov	x0, #0x0                // =0
               	sub	x1, x20, #0x20
               	mov	x17, #0xffdf            // =65503
               	movk	x17, #0x7fff, lsl #16
               	cmp	x1, x17
               	b.hi	<addr>
               	and	x3, x20, #0xffffffffffffffe0
               	add	x1, x27, x3
               	add	x2, x26, x3
               	cmp	x1, x26
               	cset	x4, ls
               	cmp	x2, x27
               	cset	x1, ls
               	orr	x1, x4, x1
               	cbz	x1, <addr>
               	mov	x1, #0x0                // =0
               	add	x0, x26, x1
               	ldp	q0, q1, [x0]
               	add	x0, x27, x1
               	stp	q0, q1, [x0]
               	add	x1, x1, #0x20
               	cmp	x1, x3
               	b.ne	<addr>
               	and	x2, x20, #0x1f
               	mov	x0, x3
               	add	x3, x27, x0
               	add	x1, x26, x0
               	cbz	w2, <addr>
               	ldrb	w1, [x1]
               	strb	w1, [x3]
               	sub	x2, x2, #0x1
               	add	x0, x0, #0x1
               	add	x3, x27, x0
               	add	x1, x26, x0
               	cbnz	w2, <addr>
               	b	<addr>
               	mov	x2, x20
               	b	<addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0x14
               	b.ls	<addr>
               	ldr	x16, [sp, #0x50]
               	add	x16, x16, #0x1
               	str	x16, [sp, #0x50]
               	ldr	x1, [sp, #0x50]
               	cmp	w1, #0x8
               	b.lt	<addr>
               	ldr	x16, [sp, #0x58]
               	add	x16, x16, #0x1
               	str	x16, [sp, #0x58]
               	ldr	x1, [sp, #0x58]
               	cmp	w1, #0x8
               	b.lt	<addr>
               	mov	x28, #0x0               // =0
               	adrp	x21, <page>
               	add	x21, x21, <lo12>
               	mov	x26, #0x0               // =0
               	add	x25, x21, x28
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x23, x0, x28
               	mov	x20, #0x0               // =0
               	add	x24, x21, x26
               	sub	x27, x25, x24
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x22, x0, x26
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	mov	x1, #0x0                // =0
               	adrp	x16, <page>
               	ldr	q1, [x16]
               	movi	v4.16b, #0x10
               	movi	v3.16b, #0x1
               	add	v0.16b, v1.16b, v3.16b
               	str	q0, [x21, x1]
               	str	q0, [x2, x1]
               	add	v1.16b, v1.16b, v4.16b
               	add	x1, x1, #0x10
               	cmp	x1, #0x40
               	b.ne	<addr>
               	mov	x0, #0x0                // =0
               	cmp	w20, #0x0
               	b.le	<addr>
               	cmp	x27, x20
               	b.lo	<addr>
               	mov	x0, x25
               	mov	x2, x20
               	mov	x1, x24
               	bl	<addr>
               	str	wzr, [sp, #0x68]
               	b	<addr>
               	ldrsw	x1, [sp, #0x68]
               	ldrsw	x0, [sp, #0x68]
               	ldrb	w0, [x22, x0]
               	strb	w0, [x23, x1]
               	ldrsw	x0, [sp, #0x68]
               	add	x0, x0, #0x1
               	str	w0, [sp, #0x68]
               	ldrsw	x0, [sp, #0x68]
               	cmp	w0, w20
               	b.lt	<addr>
               	mov	x0, x21
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x40               // =64
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	b	<addr>
               	ldrb	w1, [x24, x0]
               	strb	w1, [x25, x0]
               	add	x0, x0, #0x1
               	cmp	w0, w20
               	b.lt	<addr>
               	b	<addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0x14
               	b.le	<addr>
               	add	x26, x26, #0x1
               	cmp	w26, #0x8
               	b.lt	<addr>
               	add	x28, x28, #0x1
               	cmp	w28, #0x8
               	b.lt	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	mov	x1, #0x0                // =0
               	adrp	x16, <page>
               	ldr	q1, [x16]
               	movi	v4.16b, #0x10
               	movi	v3.16b, #0x1
               	add	v0.16b, v1.16b, v3.16b
               	str	q0, [x2, x1]
               	str	q0, [x3, x1]
               	add	v1.16b, v1.16b, v4.16b
               	add	x1, x1, #0x10
               	cmp	x1, #0x40
               	b.ne	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x40               // =64
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x4                // =4
               	ldp	x29, x30, [sp, #0x90]
               	ldr	x28, [sp, #0x40]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0xa0
               	ret
               	mov	x25, #0x0               // =0
               	adrp	x22, <page>
               	add	x22, x22, <lo12>
               	adrp	x20, <page>
               	add	x20, x20, <lo12>
               	mov	x21, #0x0               // =0
               	add	x24, x22, x25
               	sub	x26, x22, x24
               	add	x23, x20, x25
               	sub	x27, x24, x22
               	mov	x1, #0x0                // =0
               	adrp	x16, <page>
               	ldr	q1, [x16]
               	movi	v4.16b, #0x10
               	movi	v3.16b, #0x1
               	add	v0.16b, v1.16b, v3.16b
               	str	q0, [x22, x1]
               	str	q0, [x20, x1]
               	add	v1.16b, v1.16b, v4.16b
               	add	x1, x1, #0x10
               	cmp	x1, #0x40
               	b.ne	<addr>
               	mov	x0, #0x0                // =0
               	cmp	w21, #0x0
               	b.le	<addr>
               	cmp	x26, x21
               	b.lo	<addr>
               	mov	x0, x22
               	mov	x2, x21
               	mov	x1, x24
               	bl	<addr>
               	str	wzr, [sp, #0x70]
               	b	<addr>
               	ldrsw	x1, [sp, #0x70]
               	ldrsw	x0, [sp, #0x70]
               	ldrb	w0, [x23, x0]
               	strb	w0, [x20, x1]
               	ldrsw	x0, [sp, #0x70]
               	add	x0, x0, #0x1
               	str	w0, [sp, #0x70]
               	ldrsw	x0, [sp, #0x70]
               	cmp	w0, w21
               	b.lt	<addr>
               	mov	x0, x22
               	mov	x1, x20
               	mov	x2, #0x40               // =64
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	mov	x1, #0x0                // =0
               	adrp	x16, <page>
               	ldr	q1, [x16]
               	movi	v4.16b, #0x10
               	movi	v3.16b, #0x1
               	add	v0.16b, v1.16b, v3.16b
               	str	q0, [x22, x1]
               	str	q0, [x20, x1]
               	add	v1.16b, v1.16b, v4.16b
               	add	x1, x1, #0x10
               	cmp	x1, #0x40
               	b.ne	<addr>
               	mov	x0, #0x0                // =0
               	cmp	w21, #0x0
               	b.le	<addr>
               	cmp	x27, x21
               	b.lo	<addr>
               	mov	x0, x24
               	mov	x2, x21
               	mov	x1, x22
               	bl	<addr>
               	str	wzr, [sp, #0x78]
               	b	<addr>
               	ldrsw	x1, [sp, #0x78]
               	ldrsw	x0, [sp, #0x78]
               	ldrb	w0, [x20, x0]
               	strb	w0, [x23, x1]
               	ldrsw	x0, [sp, #0x78]
               	add	x0, x0, #0x1
               	str	w0, [sp, #0x78]
               	ldrsw	x0, [sp, #0x78]
               	cmp	w0, w21
               	b.lt	<addr>
               	mov	x0, x22
               	mov	x1, x20
               	mov	x2, #0x40               // =64
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	b	<addr>
               	ldrb	w1, [x22, x0]
               	strb	w1, [x24, x0]
               	add	x0, x0, #0x1
               	cmp	w0, w21
               	b.lt	<addr>
               	b	<addr>
               	ldrb	w1, [x24, x0]
               	strb	w1, [x22, x0]
               	add	x0, x0, #0x1
               	cmp	w0, w21
               	b.lt	<addr>
               	b	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0x14
               	b.le	<addr>
               	add	x25, x25, #0x1
               	cmp	w25, #0x8
               	b.lt	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	mov	x1, #0x0                // =0
               	adrp	x16, <page>
               	ldr	q1, [x16]
               	movi	v4.16b, #0x10
               	movi	v3.16b, #0x1
               	add	v0.16b, v1.16b, v3.16b
               	str	q0, [x2, x1]
               	str	q0, [x3, x1]
               	add	v1.16b, v1.16b, v4.16b
               	add	x1, x1, #0x10
               	cmp	x1, #0x40
               	b.ne	<addr>
               	ldr	x0, [x2, #0x20]
               	ldrb	w1, [x2, #0x28]
               	str	x0, [x2]
               	strb	w1, [x2, #0x8]
               	add	x1, x2, #0x29
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	add	x0, x2, #0x29
               	cmp	x1, x0
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	ldp	x29, x30, [sp, #0x90]
               	ldr	x28, [sp, #0x40]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0xa0
               	ret
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	ldr	x1, [x2]
               	ldr	x0, [x4, #0x20]
               	eor	x3, x1, x0
               	ldrb	w1, [x2, #0x8]
               	ldrb	w0, [x4, #0x28]
               	eor	x0, x1, x0
               	orr	x0, x3, x0
               	cbnz	x0, <addr>
               	ldrb	w1, [x2, #0x9]
               	ldrb	w0, [x4, #0x9]
               	cmp	w1, w0
               	b.eq	<addr>
               	mov	x0, #0x6                // =6
               	ldp	x29, x30, [sp, #0x90]
               	ldr	x28, [sp, #0x40]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0xa0
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x304              // =772
               	movk	x2, #0x102, lsl #16
               	movk	x2, #0x608, lsl #32
               	movk	x2, #0x204, lsl #48
               	str	x2, [x1]
               	mov	x2, #0x90c              // =2316
               	movk	x2, #0x306, lsl #16
               	movk	x2, #0xc10, lsl #32
               	movk	x2, #0x408, lsl #48
               	str	x2, [x1, #0x8]
               	mov	x2, #0xf14              // =3860
               	movk	x2, #0x50a, lsl #16
               	movk	x2, #0x1218, lsl #32
               	movk	x2, #0x60c, lsl #48
               	str	x2, [x1, #0x10]
               	mov	x2, #0x151c             // =5404
               	movk	x2, #0x70e, lsl #16
               	movk	x2, #0x1820, lsl #32
               	movk	x2, #0x810, lsl #48
               	str	x2, [x1, #0x18]
               	mov	x2, #0x1b24             // =6948
               	movk	x2, #0x912, lsl #16
               	str	w2, [x0, #0x20]
               	str	w2, [x1, #0x20]
               	mov	x2, #0x1e28             // =7720
               	movk	x2, #0xa14, lsl #16
               	str	w2, [x0, #0x24]
               	str	w2, [x1, #0x24]
               	mov	x2, #0x212c             // =8492
               	movk	x2, #0xb16, lsl #16
               	str	w2, [x0, #0x28]
               	str	w2, [x1, #0x28]
               	mov	x2, #0x2430             // =9264
               	movk	x2, #0xc18, lsl #16
               	str	w2, [x0, #0x2c]
               	str	w2, [x1, #0x2c]
               	mov	x2, #0x2734             // =10036
               	movk	x2, #0xd1a, lsl #16
               	str	w2, [x0, #0x30]
               	str	w2, [x1, #0x30]
               	mov	x2, #0x2a38             // =10808
               	movk	x2, #0xe1c, lsl #16
               	str	w2, [x0, #0x34]
               	str	w2, [x1, #0x34]
               	mov	x2, #0x2d3c             // =11580
               	movk	x2, #0xf1e, lsl #16
               	str	w2, [x0, #0x38]
               	str	w2, [x1, #0x38]
               	mov	x2, #0x3040             // =12352
               	movk	x2, #0x1020, lsl #16
               	str	w2, [x0, #0x3c]
               	str	w2, [x1, #0x3c]
               	ldr	x3, [x0, #0x20]
               	ldr	x4, [x0, #0x28]
               	ldr	x5, [x0, #0x30]
               	ldr	x6, [x0, #0x38]
               	str	x3, [x0]
               	str	x4, [x0, #0x8]
               	str	x5, [x0, #0x10]
               	str	x6, [x0, #0x18]
               	ldr	x2, [x1, #0x20]
               	eor	x3, x3, x2
               	ldr	x2, [x1, #0x28]
               	eor	x2, x4, x2
               	orr	x3, x3, x2
               	ldr	x2, [x1, #0x30]
               	eor	x2, x5, x2
               	orr	x3, x3, x2
               	ldr	x2, [x1, #0x38]
               	eor	x2, x6, x2
               	orr	x2, x3, x2
               	cbz	x2, <addr>
               	mov	x0, #0x7                // =7
               	ldp	x29, x30, [sp, #0x90]
               	ldr	x28, [sp, #0x40]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0xa0
               	ret
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	mov	x2, #0x40               // =64
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x8                // =8
               	ldp	x29, x30, [sp, #0x90]
               	ldr	x28, [sp, #0x40]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0xa0
               	ret
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0x90]
               	ldr	x28, [sp, #0x40]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0xa0
               	ret
               	mov	x0, #0xa                // =10
               	ldp	x29, x30, [sp, #0x90]
               	ldr	x28, [sp, #0x40]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0xa0
               	ret
               	mov	x0, #0x9                // =9
               	ldp	x29, x30, [sp, #0x90]
               	ldr	x28, [sp, #0x40]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0xa0
               	ret
               	mov	x0, #0x3                // =3
               	ldp	x29, x30, [sp, #0x90]
               	ldr	x28, [sp, #0x40]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0xa0
               	ret
               	mov	x0, #0x2                // =2
               	ldp	x29, x30, [sp, #0x90]
               	ldr	x28, [sp, #0x40]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0xa0
               	ret
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0x90]
               	ldr	x28, [sp, #0x40]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0xa0
               	ret
