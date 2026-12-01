
byte_index_addressing.aarch64:	file format elf64-littleaarch64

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

<get_s>:
               	ldrsb	x0, [x0, w1, sxtw]
               	ret

<get_u>:
               	ldrb	w0, [x0, w1, sxtw]
               	ret

<get_long>:
               	ldrsb	x0, [x0, x1]
               	ret

<get_unsigned>:
               	ldrb	w0, [x0, w1, uxtw]
               	ret

<get_reversed>:
               	ldrb	w0, [x0, w1, sxtw]
               	ret

<put>:
               	mov	x2, #-0x4d              // =-77
               	strb	w2, [x0, w1, sxtw]
               	ret

<twice_s>:
               	sxtw	x1, w1
               	ldrsb	x0, [x0, w1, sxtw]
               	mov	x17, #0x3e8             // =1000
               	mul	x1, x0, x17
               	add	x0, x1, x0
               	ret

<stored_s>:
               	strb	w2, [x0, w1, sxtw]
               	sxtb	x0, w2
               	ret

<stored_u>:
               	mov	x2, x0
               	sxtw	x1, w1
               	mov	x0, #0x2c               // =44
               	strb	w0, [x2, w1, sxtw]
               	ret

<across_pointer>:
               	ldrsb	x3, [x0, w1, sxtw]
               	mov	x4, #0x7                // =7
               	strb	w4, [x2]
               	mov	x17, #0x64              // =100
               	mul	x2, x3, x17
               	ldrsb	x0, [x0, w1, sxtw]
               	add	x0, x2, x0
               	ret

<across_index>:
               	ldrb	w4, [x0, w1, sxtw]
               	mov	x5, #0x9                // =9
               	strb	w5, [x2, w3, sxtw]
               	mov	x17, #0x64              // =100
               	mul	x2, x4, x17
               	ldrb	w0, [x0, w1, sxtw]
               	add	x0, x2, x0
               	ret

<across_equal_index>:
               	ldrb	w3, [x0, w1, sxtw]
               	mov	x4, #0xb                // =11
               	strb	w4, [x0, w2, sxtw]
               	mov	x17, #0x64              // =100
               	mul	x2, x3, x17
               	ldrb	w0, [x0, w1, sxtw]
               	add	x0, x2, x0
               	ret

<bump>:
               	ldrb	w2, [x0, w1, sxtw]
               	add	x2, x2, #0x1
               	strb	w2, [x0, w1, sxtw]
               	ret

<across_call>:
               	stp	x20, x21, [sp, #-0x30]!
               	str	x22, [sp, #0x10]
               	stp	x29, x30, [sp, #0x20]
               	add	x29, sp, #0x20
               	mov	x20, x0
               	mov	x21, x1
               	ldrb	w22, [x20, w21, sxtw]
               	mov	x0, x20
               	mov	x1, x21
               	bl	<addr>
               	mov	x17, #0x64              // =100
               	mul	x0, x22, x17
               	ldrb	w1, [x20, w21, sxtw]
               	add	x0, x0, x1
               	ldp	x29, x30, [sp, #0x20]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x30
               	ret

<across_copy>:
               	ldrb	w3, [x0, w2, sxtw]
               	ldr	x16, [x1]
               	str	x16, [x0]
               	mov	x17, #0x64              // =100
               	mul	x1, x3, x17
               	ldrb	w0, [x0, w2, sxtw]
               	add	x0, x1, x0
               	ret

<across_volatile>:
               	ldrb	w3, [x0, w1, sxtw]
               	mov	x4, #0x3                // =3
               	strb	w4, [x2]
               	mov	x17, #0x64              // =100
               	mul	x2, x3, x17
               	ldrb	w0, [x0, w1, sxtw]
               	add	x0, x2, x0
               	ret

<across_word>:
               	ldrb	w3, [x0, w1, sxtw]
               	mov	x4, #0x505              // =1285
               	movk	x4, #0x505, lsl #16
               	str	w4, [x2]
               	mov	x17, #0x64              // =100
               	mul	x2, x3, x17
               	ldrb	w0, [x0, w1, sxtw]
               	add	x0, x2, x0
               	ret

<count_zero>:
               	mov	x3, x0
               	sxtw	x1, w1
               	mov	x0, #0x0                // =0
               	cmp	x1, #0x20
               	b.lt	<addr>
               	and	x0, x1, #0xfffffffffffffff0
               	mov	x2, #0x0                // =0
               	movi	v1.2d, #0000000000000000
               	movi	v2.16b, #0x1
               	movi	v0.2d, #0000000000000000
               	add	x4, x3, x2
               	ldr	q3, [x4]
               	cmeq	v3.16b, v3.16b, v1.16b
               	and	v3.16b, v3.16b, v2.16b
               	uaddlp	v3.8h, v3.16b
               	uaddlp	v3.4s, v3.8h
               	uadalp	v0.2d, v3.4s
               	add	x2, x2, #0x10
               	cmp	x2, x0
               	b.ne	<addr>
               	ext	v1.16b, v0.16b, v0.16b, #0x8
               	add	v0.2d, v0.2d, v1.2d
               	mov	x2, v0.d[0]
               	cmp	w0, w1
               	b.ge	<addr>
               	ldrb	w5, [x3, x0]
               	cmp	w5, #0x0
               	cinc	x2, x2, eq
               	add	x0, x0, #0x1
               	cmp	w0, w1
               	b.lt	<addr>
               	mov	x0, x2
               	ret
               	mov	x2, x0
               	b	<addr>

<mark>:
               	sxtw	x1, w1
               	mul	x3, x1, x1
               	cmp	w3, w2
               	b.ge	<addr>
               	mov	x4, #0x1                // =1
               	strb	w4, [x0, x3]
               	add	x3, x3, x1
               	cmp	w3, w2
               	b.lt	<addr>
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x40
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #-0x80              // =-128
               	strb	w1, [x0]
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x78               // =120
               	strb	w2, [x1]
               	mov	x2, #-0x6f              // =-111
               	strb	w2, [x0, #0x1]
               	mov	x2, #0x89               // =137
               	strb	w2, [x1, #0x1]
               	mov	x2, #-0x5e              // =-94
               	strb	w2, [x0, #0x2]
               	mov	x2, #0x9a               // =154
               	strb	w2, [x1, #0x2]
               	mov	x2, #-0x4d              // =-77
               	strb	w2, [x0, #0x3]
               	mov	x2, #0xab               // =171
               	strb	w2, [x1, #0x3]
               	mov	x2, #-0x3c              // =-60
               	strb	w2, [x0, #0x4]
               	mov	x2, #0xbc               // =188
               	strb	w2, [x1, #0x4]
               	mov	x2, #-0x2b              // =-43
               	strb	w2, [x0, #0x5]
               	mov	x2, #0xcd               // =205
               	strb	w2, [x1, #0x5]
               	mov	x2, #-0x1a              // =-26
               	strb	w2, [x0, #0x6]
               	mov	x2, #0xde               // =222
               	strb	w2, [x1, #0x6]
               	mov	x2, #-0x9               // =-9
               	strb	w2, [x0, #0x7]
               	mov	x2, #0xef               // =239
               	strb	w2, [x1, #0x7]
               	mov	x2, #0x8                // =8
               	strb	w2, [x0, #0x8]
               	strb	wzr, [x1, #0x8]
               	mov	x2, #0x19               // =25
               	strb	w2, [x0, #0x9]
               	mov	x2, #0x11               // =17
               	strb	w2, [x1, #0x9]
               	mov	x1, #0x2a               // =42
               	strb	w1, [x0, #0xa]
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x0, #0x22               // =34
               	strb	w0, [x1, #0xa]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x2, #0x3b               // =59
               	strb	w2, [x0, #0xb]
               	mov	x2, #0x33               // =51
               	strb	w2, [x1, #0xb]
               	mov	x2, #0x4c               // =76
               	strb	w2, [x0, #0xc]
               	mov	x2, #0x44               // =68
               	strb	w2, [x1, #0xc]
               	mov	x2, #0x5d               // =93
               	strb	w2, [x0, #0xd]
               	mov	x2, #0x55               // =85
               	strb	w2, [x1, #0xd]
               	mov	x2, #0x6e               // =110
               	strb	w2, [x0, #0xe]
               	mov	x2, #0x66               // =102
               	strb	w2, [x1, #0xe]
               	mov	x2, #0x7f               // =127
               	strb	w2, [x0, #0xf]
               	mov	x2, #0x77               // =119
               	strb	w2, [x1, #0xf]
               	mov	x1, #-0x1               // =-1
               	strb	w1, [x0, #0x8]
               	adrp	x1, <page>
               	ldrsw	x1, [x1, #0x20]
               	bl	<addr>
               	cmn	w0, #0x80
               	b.ne	<addr>
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x20]
               	add	x1, x0, #0x8
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	cmn	w0, #0x1
               	b.ne	<addr>
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x20]
               	add	x1, x0, #0xf
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	cmp	w0, #0x7f
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	cmp	w0, #0x78
               	b.ne	<addr>
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x20]
               	add	x1, x0, #0x8
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	cbnz	w0, <addr>
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x20]
               	add	x1, x0, #0x7
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	cmp	w0, #0xef
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x0, x0, #0x8
               	adrp	x1, <page>
               	ldrsw	x1, [x1, #0x20]
               	sub	x1, x1, #0x8
               	bl	<addr>
               	cmn	w0, #0x80
               	b.ne	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x0, x0, #0x8
               	adrp	x1, <page>
               	ldrsw	x1, [x1, #0x20]
               	bl	<addr>
               	cmn	w0, #0x1
               	b.ne	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x0, x0, #0x8
               	adrp	x1, <page>
               	ldrsw	x1, [x1, #0x20]
               	add	x1, x1, #0x7
               	bl	<addr>
               	cmp	w0, #0x7f
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x0, x0, #0x8
               	adrp	x1, <page>
               	ldrsw	x1, [x1, #0x20]
               	sub	x1, x1, #0x1
               	bl	<addr>
               	cmp	w0, #0xef
               	b.ne	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x0, x0, #0x10
               	adrp	x1, <page>
               	ldrsw	x1, [x1, #0x20]
               	sub	x1, x1, #0x10
               	bl	<addr>
               	cmp	w0, #0x78
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x0, x0, #0x8
               	adrp	x1, <page>
               	ldrsw	x1, [x1, #0x20]
               	sub	x1, x1, #0x8
               	bl	<addr>
               	cmn	w0, #0x80
               	b.ne	<addr>
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x20]
               	add	x1, x0, #0xf
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	cmp	w0, #0x7f
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x20]
               	add	x1, x0, #0x7
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	cmp	w0, #0xef
               	b.ne	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x0, x0, #0x8
               	adrp	x1, <page>
               	ldrsw	x1, [x1, #0x20]
               	sub	x1, x1, #0x1
               	bl	<addr>
               	cmp	w0, #0xef
               	b.eq	<addr>
               	mov	x0, #0x6                // =6
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x0, x0, #0x8
               	adrp	x1, <page>
               	ldrsw	x1, [x1, #0x20]
               	sub	x1, x1, #0x3
               	mov	x2, #-0x4d              // =-77
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldrsb	x1, [x0, #0x5]
               	cmn	w1, #0x4d
               	b.ne	<addr>
               	adrp	x1, <page>
               	ldrsw	x1, [x1, #0x20]
               	add	x1, x1, #0x5
               	bl	<addr>
               	cmn	w0, #0x4d
               	b.eq	<addr>
               	mov	x0, #0x7                // =7
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x20]
               	add	x1, x0, #0x5
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x17, #-0x2d15           // =-11541
               	movk	x17, #0xfffe, lsl #16
               	cmp	w0, w17
               	b.eq	<addr>
               	mov	x0, #0x8                // =8
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x20]
               	add	x1, x0, #0x2
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x2, #0xc8               // =200
               	bl	<addr>
               	cmn	w0, #0x38
               	b.ne	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldrsb	x0, [x0, #0x2]
               	cmn	w0, #0x38
               	b.eq	<addr>
               	mov	x0, #0x9                // =9
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x20]
               	add	x1, x0, #0x2
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x2, #0x12c              // =300
               	bl	<addr>
               	cmp	w0, #0x2c
               	b.ne	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldrb	w0, [x0, #0x2]
               	cmp	w0, #0x2c
               	b.eq	<addr>
               	mov	x0, #0xa                // =10
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x0, x0, #0x8
               	adrp	x1, <page>
               	ldrsw	x1, [x1, #0x20]
               	sub	x1, x1, #0x6
               	mov	x2, #-0x81              // =-129
               	bl	<addr>
               	cmp	w0, #0x7f
               	b.ne	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldrsb	x1, [x0, #0x2]
               	cmp	w1, #0x7f
               	b.eq	<addr>
               	mov	x0, #0xb                // =11
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x2, x0, #0x4
               	mov	x1, #0x32               // =50
               	strb	w1, [x2]
               	adrp	x1, <page>
               	ldrsw	x1, [x1, #0x20]
               	add	x1, x1, #0x4
               	bl	<addr>
               	mov	x17, #0x138f            // =5007
               	cmp	w0, w17
               	b.eq	<addr>
               	mov	x0, #0xc                // =12
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x2, x0, #0x4
               	mov	x1, #0x32               // =50
               	strb	w1, [x2]
               	add	x0, x0, #0x8
               	adrp	x1, <page>
               	ldrsw	x1, [x1, #0x20]
               	sub	x1, x1, #0x4
               	bl	<addr>
               	mov	x17, #0x138f            // =5007
               	cmp	w0, w17
               	b.eq	<addr>
               	mov	x0, #0xd                // =13
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x3c               // =60
               	strb	w1, [x0, #0x6]
               	adrp	x3, <page>
               	ldrsw	x1, [x3, #0x20]
               	add	x1, x1, #0x6
               	add	x2, x0, #0x9
               	ldrsw	x3, [x3, #0x20]
               	sub	x3, x3, #0x3
               	bl	<addr>
               	mov	x17, #0x1779            // =6009
               	cmp	w0, w17
               	b.eq	<addr>
               	mov	x0, #0xe                // =14
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x3c               // =60
               	strb	w1, [x0, #0x6]
               	adrp	x2, <page>
               	ldrsw	x1, [x2, #0x20]
               	add	x1, x1, #0x6
               	ldrsw	x2, [x2, #0x20]
               	add	x3, x2, #0x5
               	mov	x2, x0
               	bl	<addr>
               	mov	x17, #0x17ac            // =6060
               	cmp	w0, w17
               	b.eq	<addr>
               	mov	x0, #0xf                // =15
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x3c               // =60
               	strb	w1, [x0, #0x6]
               	adrp	x2, <page>
               	ldrsw	x1, [x2, #0x20]
               	add	x1, x1, #0x6
               	ldrsw	x2, [x2, #0x20]
               	add	x2, x2, #0x6
               	bl	<addr>
               	mov	x17, #0x177b            // =6011
               	cmp	w0, w17
               	b.eq	<addr>
               	mov	x0, #0x10               // =16
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x3c               // =60
               	strb	w1, [x0, #0x6]
               	adrp	x2, <page>
               	ldrsw	x1, [x2, #0x20]
               	add	x1, x1, #0x6
               	ldrsw	x2, [x2, #0x20]
               	add	x2, x2, #0x7
               	bl	<addr>
               	mov	x17, #0x17ac            // =6060
               	cmp	w0, w17
               	b.eq	<addr>
               	mov	x0, #0x11               // =17
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0xff               // =255
               	strb	w1, [x0, #0x6]
               	adrp	x1, <page>
               	ldrsw	x1, [x1, #0x20]
               	add	x1, x1, #0x6
               	bl	<addr>
               	mov	x17, #0x639c            // =25500
               	cmp	w0, w17
               	b.eq	<addr>
               	mov	x0, #0x12               // =18
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	sub	x0, x29, #0x18
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldr	x16, [x1]
               	str	x16, [x0]
               	sub	x1, x29, #0x10
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	ldr	x16, [x2]
               	str	x16, [x1]
               	adrp	x2, <page>
               	ldrsw	x2, [x2, #0x20]
               	add	x2, x2, #0x3
               	bl	<addr>
               	cmp	w0, #0x19e
               	b.eq	<addr>
               	mov	x0, #0x13               // =19
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x2, x0, #0x6
               	mov	x1, #0x3c               // =60
               	strb	w1, [x2]
               	adrp	x1, <page>
               	ldrsw	x1, [x1, #0x20]
               	add	x1, x1, #0x6
               	bl	<addr>
               	mov	x17, #0x1773            // =6003
               	cmp	w0, w17
               	b.eq	<addr>
               	mov	x0, #0x14               // =20
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x3c00             // =15360
               	stur	w0, [x29, #-0x8]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldrsw	x1, [x0]
               	add	x1, x1, #0x1
               	str	x0, [sp, #0x18]
               	sub	x0, x29, #0x8
               	sub	x2, x29, #0x8
               	bl	<addr>
               	mov	x17, #0x1775            // =6005
               	cmp	w0, w17
               	b.eq	<addr>
               	mov	x0, #0x15               // =21
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	mov	x0, #0x101              // =257
               	strh	w0, [x3]
               	mov	x1, #0x2                // =2
               	str	x3, [sp, #0x10]
               	b	<addr>
               	add	x1, x1, #0x1
               	mul	x0, x1, x1
               	cmp	w0, #0x40
               	b.ge	<addr>
               	ldrb	w0, [x3, x1]
               	cbnz	w0, <addr>
               	ldr	x16, [sp, #0x18]
               	ldrsw	x0, [x16]
               	add	x2, x0, #0x40
               	str	x1, [sp, #0x8]
               	mov	x0, x3
               	bl	<addr>
               	ldr	x3, [sp, #0x10]
               	ldr	x1, [sp, #0x8]
               	b	<addr>
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x20]
               	add	x1, x0, #0x40
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	cmp	x0, #0x12
               	b.ne	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	cbz	x0, <addr>
               	mov	x0, #0x16               // =22
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
