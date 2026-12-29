
arguments_read_through_pointers.aarch64:	file format elf64-littleaarch64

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

<of_schar>:
               	sxtb	x0, w0
               	add	x0, x0, #0x1
               	ret

<of_uchar>:
               	and	x0, x0, #0xff
               	add	x0, x0, #0x1
               	ret

<of_short>:
               	sxth	x0, w0
               	add	x0, x0, #0x1
               	ret

<of_ushort>:
               	and	x0, x0, #0xffff
               	add	x0, x0, #0x1
               	ret

<of_int>:
               	sxtw	x0, w0
               	add	x0, x0, #0x1
               	ret

<of_uint>:
               	mov	w0, w0
               	add	x0, x0, #0x1
               	ret

<of_llong>:
               	sub	x0, x0, #0x1
               	ret

<of_float>:
               	fmov	d1, #2.00000000
               	fcvt	d0, s0
               	fmul	d0, d0, d1
               	ret

<of_double>:
               	fmov	d1, #2.00000000
               	fdiv	d0, d0, d1
               	ret

<of_bool>:
               	tst	x0, #0xff
               	mov	x16, #0x3               // =3
               	mov	x17, #0x4               // =4
               	csel	x0, x16, x17, ne
               	ret

<of_pointer>:
               	add	x0, x0, #0x1
               	ret

<length_of>:
               	ret

<value_of>:
               	ret

<y_of>:
               	ret

<kind_of>:
               	and	x0, x0, #0xff
               	ret

<weight_of>:
               	sxth	x0, w0
               	ret

<sum>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0xb0
               	str	x0, [sp, #0x80]
               	str	x1, [sp, #0x90]
               	str	x2, [sp, #0xa0]
               	fmov	d19, #2.00000000
               	fmadd	d0, d1, d19, d0
               	fmov	d1, #3.00000000
               	fmadd	d0, d2, d1, d0
               	fmov	d1, #4.00000000
               	fmadd	d0, d3, d1, d0
               	fmov	d1, #5.00000000
               	fmadd	d0, d4, d1, d0
               	fmov	d1, #6.00000000
               	fmadd	d0, d5, d1, d0
               	fmov	d1, #7.00000000
               	fmadd	d0, d6, d1, d0
               	fmov	d1, #8.00000000
               	fmadd	d0, d7, d1, d0
               	ldr	x0, [sp, #0x80]
               	ldr	d1, [x0]
               	fmov	d2, #9.00000000
               	fmadd	d0, d1, d2, d0
               	ldr	x0, [sp, #0x90]
               	ldrsw	x0, [x0]
               	scvtf	d1, x0
               	ldr	x0, [sp, #0xa0]
               	ldr	s2, [x0]
               	fcvt	d2, s2
               	fmadd	d0, d0, d1, d2
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret

<fib>:
               	stp	x20, x21, [sp, #-0x20]!
               	stp	x29, x30, [sp, #0x10]
               	add	x29, sp, #0x10
               	sub	x2, x0, #0x1
               	sub	x20, x0, #0x2
               	cmp	w0, #0x2
               	b.ge	<addr>
               	ldp	x29, x30, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x20
               	ret
               	mov	x0, x2
               	bl	<addr>
               	mov	x21, x0
               	mov	x0, x20
               	bl	<addr>
               	add	x0, x21, x0
               	b	<addr>

<even>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	x0, x0, #0x1
               	cmn	w0, #0x1
               	b.ne	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp], #0x10
               	ret
               	bl	<addr>
               	b	<addr>

<odd>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	x0, x0, #0x1
               	cmn	w0, #0x1
               	b.ne	<addr>
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	bl	<addr>
               	b	<addr>

<if_there>:
               	cbz	w1, <addr>
               	ldrsw	x0, [x0]
               	ret
               	mov	x0, #-0x1               // =-1
               	b	<addr>

<either>:
               	sxtw	x0, w0
               	sxth	x1, w1
               	cmp	w2, #0x0
               	csel	x0, x0, x1, ne
               	ret

<next_if>:
               	cbz	w1, <addr>
               	ldrsw	x0, [x0, #0x4]
               	ret
               	mov	x0, #-0x2               // =-2
               	b	<addr>

<bump>:
               	adrp	x1, <page>
               	ldrsw	x0, [x1, #0x30]
               	add	x0, x0, #0xa
               	str	w0, [x1, #0x30]
               	ret

<before_a_call>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	mov	x0, #0xa                // =10
               	bl	<addr>
               	mov	x17, #0x64              // =100
               	mul	x0, x0, x17
               	add	x0, x0, #0x3
               	ldp	x29, x30, [sp], #0x10
               	ret

<behind_a_call>:
               	str	x20, [sp, #-0x20]!
               	stp	x29, x30, [sp, #0x10]
               	add	x29, sp, #0x10
               	mov	x20, x0
               	mov	x0, #0xa                // =10
               	bl	<addr>
               	ldrsw	x0, [x20]
               	ldp	x29, x30, [sp, #0x10]
               	ldr	x20, [sp], #0x20
               	ret

<behind_a_store>:
               	mov	x2, #0x4d               // =77
               	str	w2, [x1]
               	ldrsw	x0, [x0]
               	ret

<in_a_loop>:
               	ldrsw	x3, [x0]
               	ldrsw	x2, [x1]
               	add	x2, x2, #0x1
               	str	w2, [x1]
               	mov	x4, #0xa                // =10
               	ldrsw	x5, [x0]
               	madd	x3, x3, x4, x5
               	add	x2, x2, #0x1
               	str	w2, [x1]
               	mov	x4, #0xa                // =10
               	ldrsw	x5, [x0]
               	madd	x3, x3, x4, x5
               	add	x2, x2, #0x1
               	str	w2, [x1]
               	mov	x4, #0xa                // =10
               	ldrsw	x0, [x0]
               	madd	x0, x3, x4, x0
               	add	x2, x2, #0x1
               	str	w2, [x1]
               	ret

<restricted>:
               	mov	x2, #0x5                // =5
               	str	w2, [x1]
               	add	x0, x0, #0x5
               	ret

<down>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	cbz	w1, <addr>
               	sub	x1, x1, #0x1
               	bl	<addr>
               	add	x0, x0, #0x1
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrsw	x0, [x0]
               	b	<addr>

<main>:
               	stp	d8, d9, [sp, #-0xf0]!
               	stp	x20, x21, [sp, #0x10]
               	stp	x22, x23, [sp, #0x20]
               	stp	x24, x25, [sp, #0x30]
               	stp	x26, x27, [sp, #0x40]
               	str	x28, [sp, #0x50]
               	stp	x29, x30, [sp, #0xe0]
               	add	x29, sp, #0xe0
               	str	x0, [sp, #0x60]
               	sxtw	x20, w0
               	str	w20, [sp, #0x60]
               	mov	x0, #-0x64              // =-100
               	sub	x0, x0, x20
               	add	x1, x20, #0xc8
               	and	x21, x1, #0xff
               	mov	x1, #-0x7530            // =-30000
               	sub	x22, x1, x20
               	mov	x17, #0xea60            // =60000
               	add	x1, x20, x17
               	and	x23, x1, #0xffff
               	mov	x17, #-0x80000000       // =-2147483648
               	add	x24, x20, x17
               	mov	x1, #0xffffffff         // =4294967295
               	sub	x25, x1, x20
               	mov	x17, #-0x8000000000000000 // =-9223372036854775808
               	add	x26, x20, x17
               	mov	x16, #0x34000000        // =872415232
               	fmov	s0, w16
               	scvtf	s1, x20
               	fmul	s8, s0, s1
               	mov	x16, #0x3cb0000000000000 // =4372995238176751616
               	fmov	d0, x16
               	scvtf	d1, x20
               	fmul	d9, d0, d1
               	cmp	w20, #0x0
               	cset	x27, gt
               	bl	<addr>
               	mov	x28, x0
               	mov	x0, x21
               	bl	<addr>
               	mov	x21, x0
               	mov	x0, x22
               	bl	<addr>
               	mov	x22, x0
               	mov	x0, x23
               	bl	<addr>
               	mov	x4, x0
               	mov	x1, x28
               	mov	x3, x22
               	mov	x2, x21
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, x24
               	bl	<addr>
               	mov	x21, x0
               	mov	x0, x25
               	bl	<addr>
               	mov	x22, x0
               	mov	x0, x26
               	bl	<addr>
               	mov	x3, x0
               	mov	x1, x21
               	mov	x2, x22
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	fmov	d0, d8
               	bl	<addr>
               	fmov	d8, d0
               	fmov	d0, d9
               	bl	<addr>
               	fmov	d9, d0
               	mov	x0, x27
               	bl	<addr>
               	mov	x21, x0
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x2, x0
               	fmov	d0, d8
               	fmov	d1, d9
               	mov	x1, x21
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x61               // =97
               	strb	w0, [sp, #0xc0]
               	add	x0, x20, #0x1
               	stur	w0, [sp, #0xc1]
               	fmov	d0, #0.50000000
               	stur	d0, [sp, #0xc5]
               	mov	x1, #0x62               // =98
               	strb	w1, [sp, #0xcd]
               	mov	x1, #-0x7               // =-7
               	sub	x1, x1, x20
               	stur	w1, [sp, #0xce]
               	fmov	d0, #1.50000000
               	scvtf	d1, x20
               	fadd	d0, d0, d1
               	stur	d0, [sp, #0xd2]
               	fmov	s0, #2.50000000
               	scvtf	s1, x20
               	fmul	s8, s0, s1
               	add	x1, x20, #0xfa
               	and	x21, x1, #0xff
               	add	x22, x20, x20, lsl #2
               	neg	x22, x22
               	bl	<addr>
               	mov	x23, x0
               	add	x0, sp, #0xc0
               	mov	x1, #0xd                // =13
               	madd	x0, x20, x1, x0
               	ldursw	x0, [x0, #0x1]
               	bl	<addr>
               	mov	x24, x0
               	ldur	d0, [sp, #0xc5]
               	bl	<addr>
               	fmov	d9, d0
               	add	x0, sp, #0xc0
               	mov	x1, #0xd                // =13
               	madd	x0, x20, x1, x0
               	ldur	d0, [x0, #0x5]
               	bl	<addr>
               	fmov	d1, d0
               	fmov	d0, d9
               	mov	x1, x23
               	mov	x2, x24
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	fmov	d0, d8
               	bl	<addr>
               	fcvt	d8, s0
               	mov	x0, x21
               	bl	<addr>
               	mov	x21, x0
               	mov	x0, x22
               	bl	<addr>
               	mov	x2, x0
               	fmov	d0, d8
               	mov	x1, x21
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	add	x0, sp, #0x98
               	scvtf	d0, x20
               	str	d0, [sp, #0x98]
               	add	x1, x20, #0x1
               	sxtw	x1, w1
               	scvtf	d1, x1
               	str	d1, [sp, #0xa0]
               	add	x1, x20, #0x2
               	sxtw	x1, w1
               	scvtf	d2, x1
               	str	d2, [sp, #0xa8]
               	add	x1, x20, #0x3
               	sxtw	x1, w1
               	scvtf	d3, x1
               	str	d3, [sp, #0xb0]
               	add	x1, x20, #0x4
               	sxtw	x1, w1
               	scvtf	d4, x1
               	str	d4, [sp, #0xb8]
               	add	x1, x20, #0x5
               	sxtw	x1, w1
               	scvtf	d5, x1
               	str	d5, [sp, #0xc0]
               	add	x1, x20, #0x6
               	sxtw	x1, w1
               	scvtf	d6, x1
               	str	d6, [sp, #0xc8]
               	add	x1, x20, #0x7
               	sxtw	x1, w1
               	scvtf	d7, x1
               	str	d7, [sp, #0xd0]
               	add	x1, x20, #0x8
               	sxtw	x1, w1
               	scvtf	d19, x1
               	str	d19, [sp, #0xd8]
               	fmov	s19, #0.25000000
               	str	s19, [sp, #0x80]
               	add	x0, x0, #0x40
               	add	x1, sp, #0x60
               	add	x2, sp, #0x80
               	bl	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	ldrsw	x1, [sp, #0x60]
               	add	x0, x1, #0xe
               	add	x20, x1, #0x64
               	bl	<addr>
               	mov	x21, x0
               	mov	x0, x20
               	bl	<addr>
               	mov	x22, x0
               	mov	x0, x20
               	bl	<addr>
               	mov	x3, x0
               	mov	x1, x21
               	mov	x2, x22
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	ldrsw	x20, [sp, #0x60]
               	add	x0, x20, #0x1
               	stp	w20, w0, [sp, #0x88]
               	cmp	w20, #0x1
               	cset	x1, gt
               	mov	x0, #0x0                // =0
               	bl	<addr>
               	mov	x21, x0
               	add	x0, sp, #0x88
               	add	x0, x0, #0x4
               	ldrsw	x1, [sp, #0x60]
               	bl	<addr>
               	mov	x22, x0
               	ldrsw	x1, [sp, #0x60]
               	add	x0, sp, #0x88
               	bl	<addr>
               	mov	x23, x0
               	add	x0, sp, #0x88
               	add	x0, x0, #0x4
               	ldrsw	x1, [sp, #0x60]
               	cmp	w1, #0x1
               	cset	x1, gt
               	bl	<addr>
               	mov	x4, x0
               	mov	x1, x21
               	mov	x3, x23
               	mov	x2, x22
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	ldrsw	x2, [sp, #0x60]
               	ldrsw	x0, [sp, #0x8c]
               	mov	x1, x20
               	bl	<addr>
               	mov	x20, x0
               	adrp	x0, <page>
               	adrp	x1, <page>
               	ldrsw	x2, [sp, #0x60]
               	cmp	w2, #0x1
               	cset	x2, gt
               	ldrsw	x0, [x0, #0xc]
               	ldrsh	x1, [x1, #0x1c]
               	bl	<addr>
               	mov	x2, x0
               	mov	x1, x20
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	adrp	x1, <page>
               	mov	x0, #0x3                // =3
               	str	w0, [x1, #0x30]
               	bl	<addr>
               	mov	x1, x0
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x1, x0
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	mov	x1, x0
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	mov	x1, x0
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x30]
               	add	x1, sp, #0x88
               	bl	<addr>
               	mov	x1, x0
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldrsw	x1, [sp, #0x60]
               	add	x0, x0, x1, lsl #2
               	mov	x1, #0x3                // =3
               	bl	<addr>
               	mov	x20, x0
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldrsw	x1, [sp, #0x60]
               	add	x0, x0, x1, lsl #2
               	mov	x1, #0x2                // =2
               	bl	<addr>
               	mov	x21, x0
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	add	x0, x0, #0xc
               	ldrsw	x1, [sp, #0x60]
               	bl	<addr>
               	mov	x4, x0
               	mov	x1, x20
               	mov	x2, x21
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	mov	x3, #0x3                // =3
               	bl	<addr>
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0xe0]
               	ldr	x28, [sp, #0x50]
               	ldp	x26, x27, [sp, #0x40]
               	ldp	x24, x25, [sp, #0x30]
               	ldp	x22, x23, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldp	d8, d9, [sp], #0xf0
               	ret
