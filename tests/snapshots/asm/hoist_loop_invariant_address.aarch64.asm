
hoist_loop_invariant_address.aarch64:	file format elf64-littleaarch64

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

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	mov	x7, #0x0                // =0
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x0, #0x100000000        // =4294967296
               	str	x0, [x4]
               	mov	x0, #0x4                // =4
               	movk	x0, #0x9, lsl #32
               	str	x0, [x4, #0x8]
               	mov	x0, #0x10               // =16
               	movk	x0, #0x19, lsl #32
               	str	x0, [x4, #0x10]
               	mov	x0, #0x24               // =36
               	movk	x0, #0x31, lsl #32
               	str	x0, [x4, #0x18]
               	mov	x0, #0x40               // =64
               	movk	x0, #0x51, lsl #32
               	str	x0, [x4, #0x20]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0xca07             // =51719
               	movk	x1, #0x3b9a, lsl #16
               	stp	x7, x1, [x0]
               	mov	x2, #0x940e             // =37902
               	movk	x2, #0x7735, lsl #16
               	mov	x1, #0x5e15             // =24085
               	movk	x1, #0xb2d0, lsl #16
               	stp	x2, x1, [x0, #0x10]
               	mov	x2, #0x281c             // =10268
               	movk	x2, #0xee6b, lsl #16
               	mov	x1, #0xf223             // =61987
               	movk	x1, #0x2a05, lsl #16
               	movk	x1, #0x1, lsl #32
               	stp	x2, x1, [x0, #0x20]
               	mov	x2, #0xbc2a             // =48170
               	movk	x2, #0x65a0, lsl #16
               	movk	x2, #0x1, lsl #32
               	mov	x1, #0x8631             // =34353
               	movk	x1, #0xa13b, lsl #16
               	movk	x1, #0x1, lsl #32
               	stp	x2, x1, [x0, #0x30]
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x0, x7
               	add	x2, x1, x0, lsl #4
               	add	x0, x0, #0x1
               	str	w0, [x2]
               	add	x3, x1, x0, lsl #4
               	cmp	w0, #0x18
               	csel	x3, x3, x7, lt
               	str	x3, [x2, #0x8]
               	cmp	w0, #0x18
               	b.lt	<addr>
               	mov	x3, #0x0                // =0
               	mov	x5, #0xa                // =10
               	mov	x6, #0x999a             // =39322
               	movk	x6, #0x1999, lsl #16
               	mov	x0, #0x0                // =0
               	mov	x1, x3
               	cmp	w1, #0x0
               	b.le	<addr>
               	mul	x2, x1, x6
               	lsr	x2, x2, #32
               	msub	x1, x2, x5, x1
               	ldrsw	x1, [x4, x1, lsl #2]
               	add	x0, x0, x1
               	mov	x1, x2
               	cmp	w1, #0x0
               	b.gt	<addr>
               	add	x7, x7, w0, sxtw
               	add	x3, x3, #0x1
               	cmp	w3, #0x1f4
               	b.lt	<addr>
               	mov	x17, #0x7b0c            // =31500
               	cmp	x7, x17
               	b.eq	<addr>
               	mov	x1, x7
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	ldr	x1, [x5]
               	mov	x0, #0x8fe5             // =36837
               	movk	x0, #0x12a2, lsl #16
               	movk	x0, #0x5f31, lsl #32
               	movk	x0, #0x8970, lsl #48
               	smulh	x2, x1, x0
               	add	x2, x2, x1
               	asr	x2, x2, #29
               	add	x4, x2, x2, lsr #63
               	ldr	x2, [x5, #0x8]
               	smulh	x3, x2, x0
               	add	x3, x3, x2
               	asr	x3, x3, #29
               	add	x3, x3, x3, lsr #63
               	add	x6, x4, x3
               	ldr	x3, [x5, #0x10]
               	smulh	x4, x3, x0
               	add	x4, x4, x3
               	asr	x4, x4, #29
               	add	x4, x4, x4, lsr #63
               	add	x7, x6, x4
               	ldr	x4, [x5, #0x18]
               	smulh	x6, x4, x0
               	add	x6, x6, x4
               	asr	x6, x6, #29
               	add	x6, x6, x6, lsr #63
               	add	x7, x7, x6
               	ldr	x5, [x5, #0x20]
               	smulh	x6, x5, x0
               	add	x6, x6, x5
               	asr	x6, x6, #29
               	add	x6, x6, x6, lsr #63
               	add	x7, x7, x6
               	smulh	x6, x1, x0
               	add	x6, x6, x1
               	asr	x6, x6, #29
               	add	x6, x6, x6, lsr #63
               	add	x7, x7, x6
               	smulh	x6, x2, x0
               	add	x6, x6, x2
               	asr	x6, x6, #29
               	add	x6, x6, x6, lsr #63
               	add	x7, x7, x6
               	smulh	x6, x3, x0
               	add	x6, x6, x3
               	asr	x6, x6, #29
               	add	x6, x6, x6, lsr #63
               	add	x7, x7, x6
               	smulh	x6, x4, x0
               	add	x6, x6, x4
               	asr	x6, x6, #29
               	add	x6, x6, x6, lsr #63
               	add	x7, x7, x6
               	smulh	x6, x5, x0
               	add	x6, x6, x5
               	asr	x6, x6, #29
               	add	x6, x6, x6, lsr #63
               	add	x7, x7, x6
               	smulh	x6, x1, x0
               	add	x6, x6, x1
               	asr	x6, x6, #29
               	add	x6, x6, x6, lsr #63
               	add	x7, x7, x6
               	smulh	x6, x2, x0
               	add	x6, x6, x2
               	asr	x6, x6, #29
               	add	x6, x6, x6, lsr #63
               	add	x7, x7, x6
               	smulh	x6, x3, x0
               	add	x6, x6, x3
               	asr	x6, x6, #29
               	add	x6, x6, x6, lsr #63
               	add	x7, x7, x6
               	smulh	x6, x4, x0
               	add	x6, x6, x4
               	asr	x6, x6, #29
               	add	x6, x6, x6, lsr #63
               	add	x7, x7, x6
               	smulh	x6, x5, x0
               	add	x6, x6, x5
               	asr	x6, x6, #29
               	add	x6, x6, x6, lsr #63
               	add	x6, x7, x6
               	cmp	x6, #0x1e
               	b.eq	<addr>
               	smulh	x6, x1, x0
               	add	x6, x6, x1
               	asr	x6, x6, #29
               	add	x7, x6, x6, lsr #63
               	smulh	x6, x2, x0
               	add	x6, x6, x2
               	asr	x6, x6, #29
               	add	x6, x6, x6, lsr #63
               	add	x7, x7, x6
               	smulh	x6, x3, x0
               	add	x6, x6, x3
               	asr	x6, x6, #29
               	add	x6, x6, x6, lsr #63
               	add	x7, x7, x6
               	smulh	x6, x4, x0
               	add	x6, x6, x4
               	asr	x6, x6, #29
               	add	x6, x6, x6, lsr #63
               	add	x7, x7, x6
               	smulh	x6, x5, x0
               	add	x6, x6, x5
               	asr	x6, x6, #29
               	add	x6, x6, x6, lsr #63
               	add	x7, x7, x6
               	smulh	x6, x1, x0
               	add	x6, x6, x1
               	asr	x6, x6, #29
               	add	x6, x6, x6, lsr #63
               	add	x7, x7, x6
               	smulh	x6, x2, x0
               	add	x6, x6, x2
               	asr	x6, x6, #29
               	add	x6, x6, x6, lsr #63
               	add	x7, x7, x6
               	smulh	x6, x3, x0
               	add	x6, x6, x3
               	asr	x6, x6, #29
               	add	x6, x6, x6, lsr #63
               	add	x7, x7, x6
               	smulh	x6, x4, x0
               	add	x6, x6, x4
               	asr	x6, x6, #29
               	add	x6, x6, x6, lsr #63
               	add	x7, x7, x6
               	smulh	x6, x5, x0
               	add	x6, x6, x5
               	asr	x6, x6, #29
               	add	x6, x6, x6, lsr #63
               	add	x6, x7, x6
               	smulh	x7, x1, x0
               	add	x1, x7, x1
               	asr	x1, x1, #29
               	add	x1, x1, x1, lsr #63
               	add	x6, x6, x1
               	smulh	x1, x2, x0
               	add	x1, x1, x2
               	asr	x1, x1, #29
               	add	x1, x1, x1, lsr #63
               	add	x2, x6, x1
               	smulh	x1, x3, x0
               	add	x1, x1, x3
               	asr	x1, x1, #29
               	add	x1, x1, x1, lsr #63
               	add	x2, x2, x1
               	smulh	x1, x4, x0
               	add	x1, x1, x4
               	asr	x1, x1, #29
               	add	x1, x1, x1, lsr #63
               	add	x1, x2, x1
               	smulh	x0, x5, x0
               	add	x0, x0, x5
               	asr	x0, x0, #29
               	add	x0, x0, x0, lsr #63
               	add	x1, x1, x0
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x2                // =2
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, #0x0                // =0
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	cbz	x0, <addr>
               	ldrsw	x2, [x0]
               	add	x1, x1, x2
               	ldr	x0, [x0, #0x8]
               	cbnz	x0, <addr>
               	cmp	x1, #0x12c
               	b.eq	<addr>
               	mov	x1, #0x0                // =0
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	cbz	x0, <addr>
               	ldrsw	x2, [x0]
               	add	x1, x1, x2
               	ldr	x0, [x0, #0x8]
               	cbnz	x0, <addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x3                // =3
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x1, <page>
               	mov	x0, #0x0                // =0
               	ldrsw	x2, [x1, #0x98]
               	add	x2, x2, #0x1
               	str	w2, [x1, #0x98]
               	add	x0, x0, #0x1
               	cmp	w0, #0x3e8
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x98]
               	cmp	w0, #0x3e8
               	b.ne	<addr>
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x98]
               	cmp	w0, #0x3e8
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x98]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x4                // =4
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x1, <page>
               	mov	x0, #0x0                // =0
               	str	w0, [x1, #0x9c]
               	mov	x2, x0
               	ldrsw	x3, [x1, #0x9c]
               	add	x2, x2, x3
               	ldrsw	x3, [x1, #0x9c]
               	add	x3, x3, #0x2
               	str	w3, [x1, #0x9c]
               	add	x0, x0, #0x1
               	cmp	w0, #0x64
               	b.lt	<addr>
               	mov	x17, #0x26ac            // =9900
               	cmp	x2, x17
               	b.ne	<addr>
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x9c]
               	cmp	w0, #0xc8
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x9c]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x5                // =5
               	ldp	x29, x30, [sp], #0x10
               	ret
               	movi	d1, #0000000000000000
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x16, <page>
               	ldr	s0, [x16, #0x68]
               	str	s0, [x0]
               	ldr	s2, [x0]
               	fadd	s1, s1, s2
               	str	s0, [x0, #0x4]
               	ldr	s2, [x0, #0x4]
               	fadd	s1, s1, s2
               	str	s0, [x0, #0x8]
               	ldr	s2, [x0, #0x8]
               	fadd	s1, s1, s2
               	str	s0, [x0, #0xc]
               	ldr	s2, [x0, #0xc]
               	fadd	s1, s1, s2
               	str	s0, [x0, #0x10]
               	ldr	s2, [x0, #0x10]
               	fadd	s1, s1, s2
               	str	s0, [x0, #0x14]
               	ldr	s2, [x0, #0x14]
               	fadd	s1, s1, s2
               	str	s0, [x0, #0x18]
               	ldr	s2, [x0, #0x18]
               	fadd	s1, s1, s2
               	str	s0, [x0, #0x1c]
               	ldr	s2, [x0, #0x1c]
               	fadd	s1, s1, s2
               	str	s0, [x0, #0x20]
               	ldr	s2, [x0, #0x20]
               	fadd	s1, s1, s2
               	str	s0, [x0, #0x24]
               	ldr	s2, [x0, #0x24]
               	fadd	s1, s1, s2
               	str	s0, [x0, #0x28]
               	ldr	s2, [x0, #0x28]
               	fadd	s1, s1, s2
               	str	s0, [x0, #0x2c]
               	ldr	s2, [x0, #0x2c]
               	fadd	s1, s1, s2
               	str	s0, [x0, #0x30]
               	ldr	s2, [x0, #0x30]
               	fadd	s1, s1, s2
               	str	s0, [x0, #0x34]
               	ldr	s2, [x0, #0x34]
               	fadd	s1, s1, s2
               	str	s0, [x0, #0x38]
               	ldr	s2, [x0, #0x38]
               	fadd	s2, s1, s2
               	str	s0, [x0, #0x3c]
               	ldr	s1, [x0, #0x3c]
               	fadd	s2, s2, s1
               	adrp	x16, <page>
               	ldr	s3, [x16, #0x6c]
               	fcmp	s2, s3
               	b.ne	<addr>
               	fcmp	s1, s0
               	b.eq	<addr>
               	movi	d1, #0000000000000000
               	str	s0, [x0]
               	ldr	s2, [x0]
               	fadd	s1, s1, s2
               	str	s0, [x0, #0x4]
               	ldr	s2, [x0, #0x4]
               	fadd	s1, s1, s2
               	str	s0, [x0, #0x8]
               	ldr	s2, [x0, #0x8]
               	fadd	s1, s1, s2
               	str	s0, [x0, #0xc]
               	ldr	s2, [x0, #0xc]
               	fadd	s1, s1, s2
               	str	s0, [x0, #0x10]
               	ldr	s2, [x0, #0x10]
               	fadd	s1, s1, s2
               	str	s0, [x0, #0x14]
               	ldr	s2, [x0, #0x14]
               	fadd	s1, s1, s2
               	str	s0, [x0, #0x18]
               	ldr	s2, [x0, #0x18]
               	fadd	s1, s1, s2
               	str	s0, [x0, #0x1c]
               	ldr	s2, [x0, #0x1c]
               	fadd	s1, s1, s2
               	str	s0, [x0, #0x20]
               	ldr	s2, [x0, #0x20]
               	fadd	s1, s1, s2
               	str	s0, [x0, #0x24]
               	ldr	s2, [x0, #0x24]
               	fadd	s1, s1, s2
               	str	s0, [x0, #0x28]
               	ldr	s2, [x0, #0x28]
               	fadd	s1, s1, s2
               	str	s0, [x0, #0x2c]
               	ldr	s2, [x0, #0x2c]
               	fadd	s1, s1, s2
               	str	s0, [x0, #0x30]
               	ldr	s2, [x0, #0x30]
               	fadd	s1, s1, s2
               	str	s0, [x0, #0x34]
               	ldr	s2, [x0, #0x34]
               	fadd	s1, s1, s2
               	str	s0, [x0, #0x38]
               	ldr	s2, [x0, #0x38]
               	fadd	s2, s1, s2
               	str	s0, [x0, #0x3c]
               	ldr	s1, [x0, #0x3c]
               	fadd	s0, s2, s1
               	fcvt	d0, s0
               	fcvt	d1, s1
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x6                // =6
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	str	x2, [x1, #0x260]
               	ldr	x2, [x1, #0x260]
               	ldrsw	x3, [x2]
               	add	x1, x0, #0x1
               	add	x0, x3, x0
               	cmp	w0, #0xc
               	b.gt	<addr>
               	mov	x0, x1
               	ldrsw	x3, [x2]
               	add	x1, x0, #0x1
               	add	x0, x3, x0
               	cmp	w0, #0xc
               	b.le	<addr>
               	cmp	w1, #0x4
               	b.ne	<addr>
               	adrp	x0, <page>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	str	x1, [x0, #0x260]
               	adrp	x2, <page>
               	ldrsw	x2, [x2, #0x14]
               	cbz	x2, <addr>
               	add	x1, x1, #0x4
               	str	x1, [x0, #0x260]
               	ldr	x0, [x0, #0x260]
               	ldrsw	x1, [x0]
               	ldrsw	x2, [x0]
               	add	x1, x1, x2
               	ldrsw	x0, [x0]
               	add	x0, x1, x0
               	cmp	w0, #0x3c
               	b.eq	<addr>
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	str	x2, [x1, #0x260]
               	ldr	x2, [x1, #0x260]
               	ldrsw	x3, [x2]
               	add	x1, x0, #0x1
               	add	x0, x3, x0
               	cmp	w0, #0xc
               	b.gt	<addr>
               	mov	x0, x1
               	ldrsw	x3, [x2]
               	add	x1, x0, #0x1
               	add	x0, x3, x0
               	cmp	w0, #0xc
               	b.le	<addr>
               	adrp	x0, <page>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	str	x2, [x0, #0x260]
               	adrp	x3, <page>
               	ldrsw	x3, [x3, #0x14]
               	cbz	x3, <addr>
               	add	x2, x2, #0x4
               	str	x2, [x0, #0x260]
               	ldr	x0, [x0, #0x260]
               	ldrsw	x2, [x0]
               	ldrsw	x3, [x0]
               	add	x2, x2, x3
               	ldrsw	x0, [x0]
               	add	x2, x2, x0
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x7                // =7
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x2a               // =42
               	ldp	x29, x30, [sp], #0x10
               	ret
