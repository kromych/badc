
early_return_before_frame.aarch64:	file format elf64-littleaarch64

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

<fib>:
               	cmp	w0, #0x2
               	b.lt	<addr>
               	stp	x20, x21, [sp, #-0x50]!
               	stp	x22, x23, [sp, #0x10]
               	stp	x24, x25, [sp, #0x20]
               	stp	x26, x27, [sp, #0x30]
               	stp	x29, x30, [sp, #0x40]
               	add	x29, sp, #0x40
               	sxtw	x26, w0
               	mov	x27, #0x0               // =0
               	sub	x24, x26, #0x1
               	mov	x25, #0x0               // =0
               	cmp	w24, #0x2
               	b.lt	<addr>
               	sub	x22, x24, #0x1
               	mov	x23, #0x0               // =0
               	cmp	w22, #0x2
               	b.lt	<addr>
               	sub	x20, x22, #0x1
               	mov	x21, #0x0               // =0
               	cmp	w20, #0x2
               	b.lt	<addr>
               	sub	x0, x20, #0x1
               	bl	<addr>
               	sub	x20, x20, #0x2
               	add	x21, x21, x0
               	cmp	w20, #0x2
               	b.ge	<addr>
               	add	x1, x21, x20
               	sub	x22, x22, #0x2
               	add	x23, x23, x1
               	cmp	w22, #0x2
               	b.ge	<addr>
               	add	x1, x23, x22
               	sub	x24, x24, #0x2
               	add	x25, x25, x1
               	cmp	w24, #0x2
               	b.ge	<addr>
               	add	x0, x25, x24
               	sub	x26, x26, #0x2
               	add	x27, x27, x0
               	cmp	w26, #0x2
               	b.ge	<addr>
               	add	x0, x27, x26
               	ldp	x29, x30, [sp, #0x40]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x50
               	ret
               	sxtw	x0, w0
               	ret

<qs>:
               	cmp	w1, w2
               	b.ge	<addr>
               	stp	x20, x21, [sp, #-0x30]!
               	str	x22, [sp, #0x10]
               	stp	x29, x30, [sp, #0x20]
               	add	x29, sp, #0x20
               	mov	x21, x0
               	mov	x22, x2
               	add	x0, x1, x22
               	sxtw	x0, w0
               	add	x0, x0, x0, lsr #63
               	asr	x0, x0, #1
               	ldr	x0, [x21, x0, lsl #3]
               	mov	x2, x22
               	mov	x20, x1
               	cmp	w20, w2
               	b.gt	<addr>
               	ldr	x3, [x21, w20, sxtw #3]
               	cmp	x3, x0
               	b.ge	<addr>
               	add	x20, x20, #0x1
               	ldr	x3, [x21, w20, sxtw #3]
               	cmp	x3, x0
               	b.lt	<addr>
               	ldr	x3, [x21, w2, sxtw #3]
               	cmp	x3, x0
               	b.le	<addr>
               	sub	x2, x2, #0x1
               	ldr	x3, [x21, w2, sxtw #3]
               	cmp	x3, x0
               	b.gt	<addr>
               	cmp	w20, w2
               	b.gt	<addr>
               	ldr	x4, [x21, w20, sxtw #3]
               	str	x3, [x21, w20, sxtw #3]
               	str	x4, [x21, w2, sxtw #3]
               	add	x20, x20, #0x1
               	sub	x2, x2, #0x1
               	cmp	w20, w2
               	b.le	<addr>
               	mov	x0, x21
               	bl	<addr>
               	mov	x1, x20
               	cmp	w1, w22
               	b.lt	<addr>
               	ldp	x29, x30, [sp, #0x20]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x30
               	ret
               	ret

<tree_sum>:
               	cbz	x0, <addr>
               	stp	x20, x21, [sp, #-0x60]!
               	stp	x22, x23, [sp, #0x10]
               	stp	x24, x25, [sp, #0x20]
               	stp	x26, x27, [sp, #0x30]
               	str	x28, [sp, #0x40]
               	stp	x29, x30, [sp, #0x50]
               	add	x29, sp, #0x50
               	mov	x26, x0
               	mov	x27, #0x0               // =0
               	ldr	x28, [x26, #0x10]
               	ldr	x23, [x26]
               	mov	x24, #0x0               // =0
               	cbz	x23, <addr>
               	ldr	x25, [x23, #0x10]
               	ldr	x20, [x23]
               	mov	x21, #0x0               // =0
               	cbz	x20, <addr>
               	ldr	x22, [x20, #0x10]
               	ldr	x0, [x20]
               	bl	<addr>
               	add	x1, x22, x0
               	ldr	x20, [x20, #0x8]
               	add	x21, x21, x1
               	cbnz	x20, <addr>
               	add	x1, x25, x21
               	ldr	x23, [x23, #0x8]
               	add	x24, x24, x1
               	cbnz	x23, <addr>
               	add	x0, x28, x24
               	ldr	x26, [x26, #0x8]
               	add	x27, x27, x0
               	cbnz	x26, <addr>
               	mov	x0, x27
               	ldp	x29, x30, [sp, #0x50]
               	ldr	x28, [sp, #0x40]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x60
               	ret
               	mov	x0, #0x0                // =0
               	ret

<narrow>:
               	sxtb	x0, w0
               	sxth	x1, w1
               	mov	x2, #0x0                // =0
               	cmp	w0, #0x0
               	b.le	<addr>
               	sub	x3, x0, #0x1
               	sub	x0, x1, x0
               	sxth	x1, w0
               	add	x0, x2, #0x1
               	sxth	x2, w0
               	mov	x0, x3
               	cmp	w0, #0x0
               	b.gt	<addr>
               	add	x0, x2, x1
               	sxth	x0, w0
               	ret

<ucount>:
               	mov	x2, #0x0                // =0
               	cmp	w0, w1
               	b.lo	<addr>
               	sub	x0, x0, x1
               	eor	x2, x2, #0x1
               	cmp	w0, w1
               	b.hs	<addr>
               	add	x0, x1, x0, lsl #2
               	mov	w0, w0
               	eor	x0, x2, x0
               	ret

<many>:
               	cmp	x0, #0x0
               	b.le	<addr>
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x40
               	stp	x20, x21, [sp, #0x10]
               	stp	x22, x23, [sp, #0x20]
               	str	x24, [sp, #0x30]
               	mov	x20, x3
               	mov	x24, x7
               	mov	x23, x6
               	mov	x22, x5
               	mov	x21, x4
               	sub	x0, x0, #0x1
               	ldr	x3, [x29, #0x10]
               	add	x1, x1, x3
               	ldr	x4, [x29, #0x18]
               	add	x2, x2, x4
               	str	x3, [sp]
               	str	x4, [sp, #0x8]
               	mov	x3, x20
               	mov	x7, x24
               	mov	x6, x23
               	mov	x5, x22
               	mov	x4, x21
               	bl	<addr>
               	add	x0, x0, x20
               	add	x0, x0, x21
               	add	x0, x0, x22
               	add	x0, x0, x23
               	add	x0, x0, x24
               	ldr	x24, [sp, #0x30]
               	ldp	x22, x23, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	eor	x0, x1, x2
               	ret

<gcd>:
               	cbz	w1, <addr>
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sdiv	w17, w0, w1
               	msub	w0, w17, w1, w0
               	adrp	x2, <page>
               	ldr	x2, [x2, <lo12>]
               	mov	x16, x1
               	mov	x1, x0
               	mov	x0, x16
               	blr	x2
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ret

<count_yield>:
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x94]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x94]
               	ret

<lex>:
               	cbz	x0, <addr>
               	str	x20, [sp, #-0x20]!
               	stp	x29, x30, [sp, #0x10]
               	add	x29, sp, #0x10
               	mov	x20, x0
               	b	<addr>
               	add	x20, x20, #0x1
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	blr	x0
               	ldrb	w0, [x20]
               	sub	x0, x0, #0x2a
               	cmp	x0, #0x10
               	b.hs	<addr>
               	adrp	x17, <page>
               	add	x17, x17, <lo12>
               	ldr	x17, [x17, x0, lsl #3]
               	br	x17
               	adrp	x0, <page>
               	mov	x1, #0x1                // =1
               	str	w1, [x0, #0x90]
               	b	<addr>
               	adrp	x0, <page>
               	str	wzr, [x0, #0x90]
               	b	<addr>
               	adrp	x0, <page>
               	mov	x1, #0x2                // =2
               	str	w1, [x0, #0x90]
               	ldp	x29, x30, [sp, #0x10]
               	ldr	x20, [sp], #0x20
               	ret
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x2c0
               	str	x20, [sp]
               	mov	x4, #0x3039             // =12345
               	mov	x0, #0x0                // =0
               	mov	x1, #0x814f             // =33103
               	movk	x1, #0xf767, lsl #16
               	movk	x1, #0x7b7e, lsl #32
               	movk	x1, #0x1405, lsl #48
               	mov	x2, #0x7f2d             // =32557
               	movk	x2, #0x4c95, lsl #16
               	movk	x2, #0xf42d, lsl #32
               	movk	x2, #0x5851, lsl #48
               	sub	x3, x29, #0x200
               	mul	x4, x4, x2
               	add	x4, x4, x1
               	lsr	x5, x4, #33
               	mov	x17, #0x40000000        // =1073741824
               	sub	x5, x5, x17
               	str	x5, [x3, x0, lsl #3]
               	add	x5, x0, #0x1
               	mul	x4, x4, x2
               	add	x4, x4, x1
               	lsr	x6, x4, #33
               	mov	x17, #0x40000000        // =1073741824
               	sub	x6, x6, x17
               	str	x6, [x3, x5, lsl #3]
               	add	x5, x0, #0x2
               	mul	x4, x4, x2
               	add	x4, x4, x1
               	lsr	x6, x4, #33
               	mov	x17, #0x40000000        // =1073741824
               	sub	x6, x6, x17
               	str	x6, [x3, x5, lsl #3]
               	add	x5, x0, #0x3
               	mul	x4, x4, x2
               	add	x4, x4, x1
               	lsr	x6, x4, #33
               	mov	x17, #0x40000000        // =1073741824
               	sub	x6, x6, x17
               	str	x6, [x3, x5, lsl #3]
               	add	x0, x0, #0x4
               	cmp	w0, #0x40
               	b.lt	<addr>
               	sub	x20, x29, #0x200
               	mov	x0, x20
               	mov	x1, #0x0                // =0
               	mov	x2, #0x3f               // =63
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	sub	x1, x0, #0x1
               	ldr	x1, [x20, x1, lsl #3]
               	ldr	x2, [x20, x0, lsl #3]
               	cmp	x1, x2
               	b.gt	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x40
               	b.lt	<addr>
               	sub	x0, x29, #0x200
               	mov	x1, #0x5                // =5
               	mov	x2, #0x5                // =5
               	bl	<addr>
               	mov	x1, #0x0                // =0
               	sub	x2, x29, #0x2a8
               	mov	x0, x1
               	mov	x17, #0x18              // =24
               	mul	x3, x0, x17
               	add	x3, x2, x3
               	add	x4, x0, #0x1
               	str	x4, [x3, #0x10]
               	lsl	x0, x0, #1
               	add	x5, x0, #0x1
               	mov	x17, #0x18              // =24
               	mul	x6, x5, x17
               	add	x6, x2, x6
               	cmp	w5, #0x7
               	csel	x5, x6, x1, lt
               	str	x5, [x3]
               	add	x0, x0, #0x2
               	mov	x17, #0x18              // =24
               	mul	x5, x0, x17
               	add	x5, x2, x5
               	cmp	w0, #0x7
               	csel	x0, x5, x1, lt
               	str	x0, [x3, #0x8]
               	mov	x0, x4
               	cmp	w0, #0x7
               	b.lt	<addr>
               	sub	x0, x29, #0x2a8
               	bl	<addr>
               	cmp	x0, #0x1c
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	ldr	x20, [sp]
               	add	sp, sp, #0x2c0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldr	x2, [x0, #0x10]
               	mov	x0, #0x1ce              // =462
               	mov	x1, #0x93               // =147
               	blr	x2
               	cmp	w0, #0x15
               	b.eq	<addr>
               	mov	x0, #0xb                // =11
               	ldr	x20, [sp]
               	add	sp, sp, #0x2c0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	x1, [x0]
               	ldr	x2, [x0, #0x8]
               	ldr	x3, [x0, #0x10]
               	ldr	x4, [x0, #0x18]
               	ldr	x5, [x0, #0x20]
               	ldr	x6, [x0, #0x28]
               	ldr	x7, [x0, #0x30]
               	ldr	x8, [x0, #0x38]
               	ldr	x9, [x0, #0x40]
               	ldr	x10, [x0, #0x48]
               	ldr	x11, [x0, #0x50]
               	ldr	x0, [x0, #0x58]
               	add	x1, x1, #0x10
               	add	x1, x1, x2, lsl #1
               	add	x2, x3, x3, lsl #1
               	add	x1, x1, x2
               	add	x1, x1, x4, lsl #2
               	add	x2, x5, x5, lsl #2
               	add	x1, x1, x2
               	mov	x17, #0x6               // =6
               	mul	x2, x6, x17
               	add	x1, x1, x2
               	mov	x17, #0x7               // =7
               	mul	x2, x7, x17
               	add	x1, x1, x2
               	add	x1, x1, x8, lsl #3
               	add	x2, x9, x9, lsl #3
               	add	x1, x1, x2
               	mov	x17, #0xa               // =10
               	mul	x2, x10, x17
               	add	x1, x1, x2
               	mov	x17, #0xb               // =11
               	mul	x2, x11, x17
               	add	x1, x1, x2
               	mov	x17, #0xc               // =12
               	mul	x0, x0, x17
               	add	x0, x1, x0
               	cmp	x0, #0x29a
               	b.eq	<addr>
               	mov	x0, #0xd                // =13
               	ldr	x20, [sp]
               	add	sp, sp, #0x2c0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x94]
               	cbz	w0, <addr>
               	mov	x0, #0xe                // =14
               	ldr	x20, [sp]
               	add	sp, sp, #0x2c0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x20, <page>
               	add	x20, x20, <lo12>
               	b	<addr>
               	add	x20, x20, #0x1
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	blr	x0
               	ldrb	w0, [x20]
               	sub	x0, x0, #0x2a
               	cmp	x0, #0x10
               	b.hs	<addr>
               	adrp	x17, <page>
               	add	x17, x17, <lo12>
               	ldr	x17, [x17, x0, lsl #3]
               	br	x17
               	adrp	x0, <page>
               	mov	x1, #0x1                // =1
               	str	w1, [x0, #0x90]
               	b	<addr>
               	adrp	x0, <page>
               	str	wzr, [x0, #0x90]
               	b	<addr>
               	adrp	x0, <page>
               	mov	x1, #0x2                // =2
               	str	w1, [x0, #0x90]
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x94]
               	cmp	w0, #0x5
               	b.ne	<addr>
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x90]
               	cmp	w0, #0x2
               	b.eq	<addr>
               	mov	x0, #0xf                // =15
               	ldr	x20, [sp]
               	add	sp, sp, #0x2c0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	ldr	x20, [sp]
               	add	sp, sp, #0x2c0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x3                // =3
               	ldr	x20, [sp]
               	add	sp, sp, #0x2c0
               	ldp	x29, x30, [sp], #0x10
               	ret
