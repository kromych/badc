
store_of_constant.aarch64:	file format elf64-littleaarch64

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

<put_fields>:
               	mov	x1, #0x17f              // =383
               	strb	w1, [x0, #0x1]
               	mov	x1, #0x2345             // =9029
               	movk	x1, #0x1, lsl #16
               	strh	w1, [x0, #0x2]
               	mov	x1, #0x1                // =1
               	movk	x1, #0x8000, lsl #16
               	str	w1, [x0, #0x4]
               	mov	x1, #-0x80000000        // =-2147483648
               	str	x1, [x0, #0x8]
               	ret

<put_q>:
               	mov	x1, #0x7fffffff         // =2147483647
               	str	x1, [x0]
               	mov	x1, #0x80000000         // =2147483648
               	str	x1, [x0, #0x8]
               	mov	x1, #-0x80000001        // =-2147483649
               	str	x1, [x0, #0x10]
               	str	xzr, [x0, #0x18]
               	ret

<put_at>:
               	mov	x2, #0xc3               // =195
               	strb	w2, [x0, x1]
               	ret

<put_at32>:
               	mov	x2, #-0x7               // =-7
               	str	w2, [x0, x1, lsl #2]
               	ret

<fill>:
               	mov	x1, #0x0                // =0
               	mov	x2, #-0x12c             // =-300
               	strh	w2, [x0, x1, lsl #1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x5
               	b.lt	<addr>
               	ret

<put_volatile>:
               	mov	x1, #0xbeef             // =48879
               	movk	x1, #0xdead, lsl #16
               	str	w1, [x0]
               	str	wzr, [x0, #0x10]
               	ret

<put_packed>:
               	mov	x1, #-0x3               // =-3
               	stur	x1, [x0, #0x1]
               	mov	x1, #0x3344             // =13124
               	movk	x1, #0x1122, lsl #16
               	stur	w1, [x0, #0x9]
               	ret

<put_float>:
               	fmov	s0, #1.50000000
               	str	s0, [x0]
               	mov	x16, #0x80000000        // =2147483648
               	fmov	s0, w16
               	str	s0, [x0, #0x4]
               	str	xzr, [x1]
               	mov	x16, #-0x8000000000000000 // =-9223372036854775808
               	fmov	d0, x16
               	str	d0, [x1, #0x8]
               	ret

<both>:
               	mov	x2, x0
               	mov	x0, #0x9                // =9
               	str	x0, [x1]
               	str	x0, [x2]
               	ret

<read_then_clear>:
               	ldrb	w2, [x0]
               	mov	x0, #0x0                // =0
               	strb	w0, [x1]
               	cbz	x2, <addr>
               	mov	x0, #0x1                // =1
               	ret
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0xe0
               	add	x0, sp, #0x68
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	bl	<addr>
               	ldrb	w0, [sp, #0x69]
               	cmp	w0, #0x7f
               	b.ne	<addr>
               	ldrh	w0, [sp, #0x6a]
               	mov	x17, #0x2345            // =9029
               	cmp	w0, w17
               	b.ne	<addr>
               	ldr	w0, [sp, #0x6c]
               	mov	x17, #0x1               // =1
               	movk	x17, #0x8000, lsl #16
               	cmp	w0, w17
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	x0, [sp, #0x70]
               	mov	x17, #-0x80000000       // =-2147483648
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, sp, #0xb0
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldr	x16, [x1, #0x20]
               	str	x16, [x0, #0x20]
               	bl	<addr>
               	ldr	x0, [sp, #0xb0]
               	mov	x17, #0x7fffffff        // =2147483647
               	cmp	x0, x17
               	b.ne	<addr>
               	ldr	x0, [sp, #0xb8]
               	mov	x17, #0x80000000        // =2147483648
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	x0, [sp, #0xc0]
               	mov	x17, #-0x80000001       // =-2147483649
               	cmp	x0, x17
               	b.ne	<addr>
               	ldr	x0, [sp, #0xc8]
               	cbnz	x0, <addr>
               	mov	x0, #-0x5555555555555556 // =-6148914691236517206
               	str	x0, [sp, #0x8]
               	mov	x0, #0x3                // =3
               	str	x0, [sp, #0xd8]
               	ldr	x1, [sp, #0xd8]
               	add	x0, sp, #0x8
               	bl	<addr>
               	add	x1, sp, #0x8
               	ldrb	w0, [sp, #0xb]
               	cmp	w0, #0xc3
               	b.ne	<addr>
               	mov	x0, #0x0                // =0
               	ldrb	w2, [x1, x0]
               	cmp	w2, #0xaa
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x3
               	b.lt	<addr>
               	add	x0, sp, #0x8
               	add	x1, x0, #0x4
               	mov	x0, #0x0                // =0
               	ldrb	w2, [x1, x0]
               	cmp	w2, #0xaa
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	add	x0, sp, #0x28
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x0, x0, #0x8
               	ldr	x1, [sp, #0xd8]
               	neg	x1, x1
               	add	x1, x1, #0x2
               	bl	<addr>
               	ldrsw	x0, [sp, #0x28]
               	cmp	w0, #0x1
               	b.ne	<addr>
               	ldrsw	x0, [sp, #0x2c]
               	cmn	w0, #0x7
               	b.ne	<addr>
               	ldrsw	x0, [sp, #0x30]
               	cmp	w0, #0x3
               	b.ne	<addr>
               	ldrsw	x0, [sp, #0x34]
               	cmp	w0, #0x4
               	b.eq	<addr>
               	mov	x0, #0x7                // =7
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, sp, #0x38
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldr	x16, [x1]
               	str	x16, [x0]
               	ldr	w16, [x1, #0x8]
               	str	w16, [x0, #0x8]
               	mov	x1, #0x5                // =5
               	bl	<addr>
               	ldrsh	x0, [sp, #0x38]
               	cmn	w0, #0x12c
               	b.eq	<addr>
               	mov	x0, #0x8                // =8
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrsh	x0, [sp, #0x3a]
               	cmn	w0, #0x12c
               	b.ne	<addr>
               	ldrsh	x0, [sp, #0x3c]
               	cmn	w0, #0x12c
               	b.ne	<addr>
               	ldrsh	x0, [sp, #0x3e]
               	cmn	w0, #0x12c
               	b.ne	<addr>
               	ldrsh	x0, [sp, #0x40]
               	cmn	w0, #0x12c
               	b.ne	<addr>
               	ldrsh	x0, [sp, #0x42]
               	cmp	w0, #0x63
               	b.eq	<addr>
               	mov	x0, #0x9                // =9
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, sp, #0x80
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	bl	<addr>
               	ldr	w0, [sp, #0x80]
               	mov	x17, #0xbeef            // =48879
               	movk	x17, #0xdead, lsl #16
               	cmp	w0, w17
               	b.ne	<addr>
               	ldr	w0, [sp, #0x90]
               	cbnz	w0, <addr>
               	add	x0, sp, #0x48
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldr	x16, [x1]
               	str	x16, [x0]
               	ldr	w16, [x1, #0x8]
               	str	w16, [x0, #0x8]
               	ldrb	w16, [x1, #0xc]
               	strb	w16, [x0, #0xc]
               	bl	<addr>
               	ldur	x0, [sp, #0x49]
               	cmn	x0, #0x3
               	b.ne	<addr>
               	ldursw	x0, [sp, #0x51]
               	mov	x17, #0x3344            // =13124
               	movk	x17, #0x1122, lsl #16
               	cmp	w0, w17
               	b.eq	<addr>
               	mov	x0, #0xb                // =11
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, sp, #0x58
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldr	x16, [x1]
               	str	x16, [x0]
               	ldr	w16, [x1, #0x8]
               	str	w16, [x0, #0x8]
               	add	x1, sp, #0x98
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldr	x16, [x2, #0x10]
               	str	x16, [x1, #0x10]
               	bl	<addr>
               	ldr	s0, [sp, #0x58]
               	str	s0, [sp, #0x20]
               	ldr	w0, [sp, #0x20]
               	mov	x17, #0x3fc00000        // =1069547520
               	cmp	w0, w17
               	b.ne	<addr>
               	ldr	s0, [sp, #0x5c]
               	str	s0, [sp, #0x20]
               	ldr	w0, [sp, #0x20]
               	mov	x17, #0x80000000        // =2147483648
               	cmp	w0, w17
               	b.ne	<addr>
               	ldr	s0, [sp, #0x60]
               	fmov	s1, #9.00000000
               	fcmp	s0, s1
               	b.eq	<addr>
               	mov	x0, #0xc                // =12
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	d0, [sp, #0x98]
               	fmov	x0, d0
               	cbnz	x0, <addr>
               	ldr	d0, [sp, #0xa0]
               	fmov	x0, d0
               	mov	x17, #-0x8000000000000000 // =-9223372036854775808
               	cmp	x0, x17
               	b.ne	<addr>
               	ldr	d0, [sp, #0xa8]
               	fmov	d1, #9.00000000
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0xd                // =13
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	str	xzr, [sp, #0x10]
               	str	xzr, [sp, #0x18]
               	add	x0, sp, #0x10
               	add	x1, sp, #0x18
               	bl	<addr>
               	ldr	x0, [sp, #0x10]
               	cmp	x0, #0x9
               	b.ne	<addr>
               	ldr	x0, [sp, #0x18]
               	cmp	x0, #0x9
               	b.eq	<addr>
               	mov	x0, #0xe                // =14
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x5                // =5
               	strb	w0, [sp, #0x20]
               	add	x0, sp, #0x20
               	add	x1, sp, #0x20
               	bl	<addr>
               	cbz	w0, <addr>
               	ldrb	w0, [sp, #0x20]
               	cbz	w0, <addr>
               	mov	x0, #0x10               // =16
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, sp, #0x20
               	add	x1, sp, #0x20
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x11               // =17
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0xa                // =10
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x6                // =6
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
