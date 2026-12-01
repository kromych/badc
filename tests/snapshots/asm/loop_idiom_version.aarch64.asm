
loop_idiom_version.aarch64:	file format elf64-littleaarch64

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
               	cbz	w2, <addr>
               	add	x0, x0, #0x1
               	ldrb	w3, [x1], #0x1
               	sturb	w3, [x0, #-0x1]
               	sub	x2, x2, #0x1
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
               	stp	x20, x21, [sp, #-0x80]!
               	stp	x22, x23, [sp, #0x10]
               	stp	x24, x25, [sp, #0x20]
               	str	x26, [sp, #0x30]
               	stp	x29, x30, [sp, #0x70]
               	add	x29, sp, #0x70
               	mov	x25, #0x0               // =0
               	adrp	x20, <page>
               	add	x20, x20, <lo12>
               	mov	x24, #0x0               // =0
               	add	x22, x20, x25
               	mov	x21, #0x0               // =0
               	add	x23, x20, x24
               	sub	x26, x22, x23
               	mov	x0, #0x0                // =0
               	add	x1, x0, #0x1
               	strb	w1, [x20, x0]
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	strb	w1, [x2, x0]
               	add	x3, x0, #0x2
               	strb	w3, [x20, x1]
               	strb	w3, [x2, x1]
               	add	x1, x0, #0x3
               	strb	w1, [x20, x3]
               	strb	w1, [x2, x3]
               	add	x0, x0, #0x4
               	strb	w0, [x20, x1]
               	strb	w0, [x2, x1]
               	cmp	w0, #0x40
               	b.lt	<addr>
               	mov	x0, x22
               	mov	x2, x21
               	mov	x1, x23
               	bl	<addr>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	add	x0, x1, x25
               	add	x1, x1, x24
               	stur	wzr, [x29, #-0x10]
               	b	<addr>
               	ldursw	x2, [x29, #-0x10]
               	ldursw	x3, [x29, #-0x10]
               	ldrb	w3, [x1, x3]
               	strb	w3, [x0, x2]
               	ldursw	x2, [x29, #-0x10]
               	add	x2, x2, #0x1
               	stur	w2, [x29, #-0x10]
               	ldursw	x2, [x29, #-0x10]
               	cmp	w2, w21
               	b.lt	<addr>
               	mov	x0, x20
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x40               // =64
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	mov	x0, #0x0                // =0
               	add	x1, x0, #0x1
               	strb	w1, [x20, x0]
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	strb	w1, [x2, x0]
               	add	x3, x0, #0x2
               	strb	w3, [x20, x1]
               	strb	w3, [x2, x1]
               	add	x1, x0, #0x3
               	strb	w1, [x20, x3]
               	strb	w1, [x2, x3]
               	add	x0, x0, #0x4
               	strb	w0, [x20, x1]
               	strb	w0, [x2, x1]
               	cmp	w0, #0x40
               	b.lt	<addr>
               	cmp	w21, #0x0
               	b.ls	<addr>
               	cmp	x26, x21
               	b.lo	<addr>
               	mov	x0, x22
               	mov	x2, x21
               	mov	x1, x23
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x2, x0, x25
               	add	x3, x0, x24
               	stur	wzr, [x29, #-0x8]
               	b	<addr>
               	ldursw	x0, [x29, #-0x8]
               	ldursw	x1, [x29, #-0x8]
               	ldrb	w1, [x3, x1]
               	strb	w1, [x2, x0]
               	ldursw	x0, [x29, #-0x8]
               	add	x0, x0, #0x1
               	stur	w0, [x29, #-0x8]
               	ldursw	x0, [x29, #-0x8]
               	cmp	w0, w21
               	b.lt	<addr>
               	mov	x0, x20
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x40               // =64
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	b	<addr>
               	mov	x0, x22
               	mov	x2, x21
               	mov	x1, x23
               	cmp	w2, #0x0
               	b.ls	<addr>
               	ldrb	w3, [x1]
               	strb	w3, [x0]
               	add	x0, x0, #0x1
               	add	x1, x1, #0x1
               	sub	x2, x2, #0x1
               	cmp	w2, #0x0
               	b.hi	<addr>
               	b	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0x14
               	b.ls	<addr>
               	add	x24, x24, #0x1
               	cmp	w24, #0x8
               	b.lt	<addr>
               	add	x25, x25, #0x1
               	cmp	w25, #0x8
               	b.lt	<addr>
               	mov	x22, #0x0               // =0
               	mov	x21, #0x0               // =0
               	mov	x20, #0x0               // =0
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	add	x2, x0, #0x1
               	strb	w2, [x1, x0]
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	strb	w2, [x3, x0]
               	add	x4, x0, #0x2
               	strb	w4, [x1, x2]
               	strb	w4, [x3, x2]
               	add	x2, x0, #0x3
               	strb	w2, [x1, x4]
               	strb	w2, [x3, x4]
               	add	x0, x0, #0x4
               	strb	w0, [x1, x2]
               	strb	w0, [x3, x2]
               	cmp	w0, #0x40
               	b.lt	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x1, x0, x22
               	add	x2, x0, x21
               	mov	x0, #0x0                // =0
               	cmp	w20, #0x0
               	b.le	<addr>
               	sub	x3, x1, x2
               	cmp	x3, x20
               	b.lo	<addr>
               	mov	x0, x1
               	mov	x1, x2
               	mov	x2, x20
               	bl	<addr>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	add	x0, x1, x22
               	add	x1, x1, x21
               	stur	wzr, [x29, #-0x28]
               	b	<addr>
               	ldursw	x2, [x29, #-0x28]
               	ldursw	x3, [x29, #-0x28]
               	ldrb	w3, [x1, x3]
               	strb	w3, [x0, x2]
               	ldursw	x2, [x29, #-0x28]
               	add	x2, x2, #0x1
               	stur	w2, [x29, #-0x28]
               	ldursw	x2, [x29, #-0x28]
               	cmp	w2, w20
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
               	ldrb	w3, [x2, x0]
               	strb	w3, [x1, x0]
               	add	x0, x0, #0x1
               	cmp	w0, w20
               	b.lt	<addr>
               	b	<addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0x14
               	b.le	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0x8
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x8
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	add	x2, x0, #0x1
               	strb	w2, [x1, x0]
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	strb	w2, [x3, x0]
               	add	x4, x0, #0x2
               	strb	w4, [x1, x2]
               	strb	w4, [x3, x2]
               	add	x2, x0, #0x3
               	strb	w2, [x1, x4]
               	strb	w2, [x3, x4]
               	add	x0, x0, #0x4
               	strb	w0, [x1, x2]
               	strb	w0, [x3, x2]
               	cmp	w0, #0x40
               	b.lt	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x40               // =64
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x4                // =4
               	ldp	x29, x30, [sp, #0x70]
               	ldr	x26, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x80
               	ret
               	mov	x23, #0x0               // =0
               	mov	x20, #0x0               // =0
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	add	x2, x0, #0x1
               	strb	w2, [x1, x0]
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	strb	w2, [x3, x0]
               	add	x4, x0, #0x2
               	strb	w4, [x1, x2]
               	strb	w4, [x3, x2]
               	add	x2, x0, #0x3
               	strb	w2, [x1, x4]
               	strb	w2, [x3, x4]
               	add	x0, x0, #0x4
               	strb	w0, [x1, x2]
               	strb	w0, [x3, x2]
               	cmp	w0, #0x40
               	b.lt	<addr>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	add	x2, x1, x23
               	mov	x0, #0x0                // =0
               	cmp	w20, #0x0
               	b.le	<addr>
               	sub	x3, x1, x2
               	cmp	x3, x20
               	b.lo	<addr>
               	mov	x0, x1
               	mov	x1, x2
               	mov	x2, x20
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x1, x0, x23
               	stur	wzr, [x29, #-0x20]
               	b	<addr>
               	ldursw	x2, [x29, #-0x20]
               	ldursw	x3, [x29, #-0x20]
               	ldrb	w3, [x1, x3]
               	strb	w3, [x0, x2]
               	ldursw	x2, [x29, #-0x20]
               	add	x2, x2, #0x1
               	stur	w2, [x29, #-0x20]
               	ldursw	x2, [x29, #-0x20]
               	cmp	w2, w20
               	b.lt	<addr>
               	adrp	x21, <page>
               	add	x21, x21, <lo12>
               	adrp	x22, <page>
               	add	x22, x22, <lo12>
               	mov	x0, x21
               	mov	x1, x22
               	mov	x2, #0x40               // =64
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	mov	x0, #0x0                // =0
               	add	x1, x0, #0x1
               	strb	w1, [x21, x0]
               	strb	w1, [x22, x0]
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	add	x2, x0, #0x2
               	strb	w2, [x3, x1]
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	strb	w2, [x4, x1]
               	add	x1, x0, #0x3
               	strb	w1, [x3, x2]
               	strb	w1, [x4, x2]
               	add	x0, x0, #0x4
               	strb	w0, [x3, x1]
               	strb	w0, [x4, x1]
               	cmp	w0, #0x40
               	b.lt	<addr>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	add	x2, x1, x23
               	mov	x0, #0x0                // =0
               	cmp	w20, #0x0
               	b.le	<addr>
               	sub	x3, x2, x1
               	cmp	x3, x20
               	b.lo	<addr>
               	mov	x0, x2
               	mov	x2, x20
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x1, x0, x23
               	stur	wzr, [x29, #-0x18]
               	b	<addr>
               	ldursw	x2, [x29, #-0x18]
               	ldursw	x3, [x29, #-0x18]
               	ldrb	w3, [x0, x3]
               	strb	w3, [x1, x2]
               	ldursw	x2, [x29, #-0x18]
               	add	x2, x2, #0x1
               	stur	w2, [x29, #-0x18]
               	ldursw	x2, [x29, #-0x18]
               	cmp	w2, w20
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
               	ldrb	w3, [x1, x0]
               	strb	w3, [x2, x0]
               	add	x0, x0, #0x1
               	cmp	w0, w20
               	b.lt	<addr>
               	b	<addr>
               	ldrb	w3, [x2, x0]
               	strb	w3, [x1, x0]
               	add	x0, x0, #0x1
               	cmp	w0, w20
               	b.lt	<addr>
               	b	<addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0x14
               	b.le	<addr>
               	add	x23, x23, #0x1
               	cmp	w23, #0x8
               	b.lt	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x1, x0, #0x20
               	mov	x2, #0x0                // =0
               	add	x3, x2, #0x1
               	strb	w3, [x0, x2]
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	strb	w3, [x4, x2]
               	add	x5, x2, #0x2
               	strb	w5, [x0, x3]
               	strb	w5, [x4, x3]
               	add	x3, x2, #0x3
               	strb	w3, [x0, x5]
               	strb	w3, [x4, x5]
               	add	x2, x2, #0x4
               	strb	w2, [x0, x3]
               	strb	w2, [x4, x3]
               	cmp	w2, #0x40
               	b.lt	<addr>
               	mov	x2, #0x9                // =9
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x1, x0, #0x9
               	add	x2, x0, #0x29
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x0, x0, #0x9
               	cmp	x1, x0
               	b.ne	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x1, x0, #0x29
               	cmp	x2, x1
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	ldp	x29, x30, [sp, #0x70]
               	ldr	x26, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x80
               	ret
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	add	x1, x1, #0x20
               	mov	x2, #0x9                // =9
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldrb	w0, [x0, #0x9]
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldrb	w1, [x1, #0x9]
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x6                // =6
               	ldp	x29, x30, [sp, #0x70]
               	ldr	x26, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x80
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x2, #0x304              // =772
               	movk	x2, #0x102, lsl #16
               	str	w2, [x0]
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	str	w2, [x1]
               	mov	x2, #0x608              // =1544
               	movk	x2, #0x204, lsl #16
               	str	w2, [x0, #0x4]
               	str	w2, [x1, #0x4]
               	mov	x2, #0x90c              // =2316
               	movk	x2, #0x306, lsl #16
               	str	w2, [x0, #0x8]
               	str	w2, [x1, #0x8]
               	mov	x2, #0xc10              // =3088
               	movk	x2, #0x408, lsl #16
               	str	w2, [x0, #0xc]
               	str	w2, [x1, #0xc]
               	mov	x2, #0xf14              // =3860
               	movk	x2, #0x50a, lsl #16
               	str	w2, [x0, #0x10]
               	str	w2, [x1, #0x10]
               	mov	x2, #0x1218             // =4632
               	movk	x2, #0x60c, lsl #16
               	str	w2, [x0, #0x14]
               	str	w2, [x1, #0x14]
               	mov	x2, #0x151c             // =5404
               	movk	x2, #0x70e, lsl #16
               	str	w2, [x0, #0x18]
               	str	w2, [x1, #0x18]
               	mov	x2, #0x1820             // =6176
               	movk	x2, #0x810, lsl #16
               	str	w2, [x0, #0x1c]
               	str	w2, [x1, #0x1c]
               	mov	x2, #0x1b24             // =6948
               	movk	x2, #0x912, lsl #16
               	str	w2, [x0, #0x20]
               	str	w2, [x1, #0x20]
               	mov	x2, #0x1e28             // =7720
               	movk	x2, #0xa14, lsl #16
               	str	w2, [x0, #0x24]
               	str	w2, [x1, #0x24]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x2, #0x212c             // =8492
               	movk	x2, #0xb16, lsl #16
               	str	w2, [x0, #0x28]
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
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
               	add	x1, x0, #0x20
               	mov	x2, #0x20               // =32
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x1, x0, #0x20
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x2, #0x20               // =32
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x7                // =7
               	ldp	x29, x30, [sp, #0x70]
               	ldr	x26, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x80
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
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
               	ldp	x29, x30, [sp, #0x70]
               	ldr	x26, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x80
               	ret
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0x70]
               	ldr	x26, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x80
               	ret
               	mov	x0, #0xa                // =10
               	ldp	x29, x30, [sp, #0x70]
               	ldr	x26, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x80
               	ret
               	mov	x0, #0x9                // =9
               	ldp	x29, x30, [sp, #0x70]
               	ldr	x26, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x80
               	ret
               	mov	x0, #0x3                // =3
               	ldp	x29, x30, [sp, #0x70]
               	ldr	x26, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x80
               	ret
               	mov	x0, #0x2                // =2
               	ldp	x29, x30, [sp, #0x70]
               	ldr	x26, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x80
               	ret
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0x70]
               	ldr	x26, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x80
               	ret
