
call_result_into_member.aarch64:	file format elf64-littleaarch64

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

<keep>:
               	adrp	x1, <page>
               	str	x0, [x1, #0x20]
               	ret

<mk_U1>:
               	and	x0, x0, #0xff
               	ret

<mk_U2>:
               	and	x0, x0, #0xffff
               	ret

<mk_U3>:
               	and	x0, x0, #0xff
               	orr	x0, x0, #0x200
               	orr	x0, x0, #0x30000
               	ret

<mk_B4>:
               	and	x0, x0, #0xfffff
               	orr	x0, x0, #0x3ff00000
               	ret

<mk_U5>:
               	and	x0, x0, #0xff
               	orr	x0, x0, #0x200
               	orr	x0, x0, #0x30000
               	orr	x0, x0, #0x4000000
               	mov	x17, #0x500000000       // =21474836480
               	orr	x0, x0, x17
               	ret

<mk_U6>:
               	and	x0, x0, #0xffff
               	orr	x0, x0, #0x20000
               	orr	x0, x0, #0x300000000
               	ret

<mk_U7>:
               	and	x0, x0, #0xff
               	orr	x0, x0, #0x200
               	orr	x0, x0, #0x30000
               	orr	x0, x0, #0x4000000
               	mov	x17, #0x60500000000     // =6618544603136
               	orr	x0, x0, x17
               	orr	x0, x0, #0x7000000000000
               	ret

<mk_U12>:
               	mov	w0, w0
               	orr	x0, x0, #0x200000000
               	mov	x1, #0x3                // =3
               	ret

<mk_F3>:
               	sxtw	x0, w0
               	scvtf	s0, x0
               	fmov	s1, #2.00000000
               	fmov	s2, #3.00000000
               	ret

<mk_FI>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	sxtw	x0, w0
               	mov	x1, sp
               	str	xzr, [x1]
               	str	wzr, [x1, #0x8]
               	scvtf	s0, x0
               	str	s0, [sp]
               	mov	x0, #0x2                // =2
               	str	w0, [sp, #0x4]
               	mov	x1, #0x3                // =3
               	strb	w1, [sp, #0x8]
               	ldr	x0, [sp]
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<local_U1>:
               	str	x20, [sp, #-0x30]!
               	stp	x29, x30, [sp, #0x20]
               	add	x29, sp, #0x20
               	mov	x20, x0
               	mov	x0, #0x55               // =85
               	strb	w0, [sp, #0x19]
               	mov	x0, x20
               	bl	<addr>
               	and	x0, x0, #0xff
               	strb	w0, [sp, #0x18]
               	add	x0, sp, #0x18
               	bl	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldrb	w0, [x0, #0x1]
               	cmp	w0, #0x55
               	mov	x1, #0x0                // =0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x18]
               	cmp	w0, w20
               	cset	x1, eq
               	mov	x0, x1
               	ldp	x29, x30, [sp, #0x20]
               	ldr	x20, [sp], #0x30
               	ret

<param_U1>:
               	str	x20, [sp, #-0x30]!
               	stp	x29, x30, [sp, #0x20]
               	add	x29, sp, #0x20
               	str	x8, [sp, #0x18]
               	mov	x20, x0
               	mov	x0, x1
               	bl	<addr>
               	and	x0, x0, #0xff
               	strb	w0, [x20]
               	mov	x16, x20
               	ldr	x17, [sp, #0x18]
               	ldp	x0, x1, [x16]
               	stp	x0, x1, [x17]
               	ldp	x0, x1, [x16, #0x10]
               	stp	x0, x1, [x17, #0x10]
               	ldp	x0, x1, [x16, #0x20]
               	stp	x0, x1, [x17, #0x20]
               	mov	x0, x17
               	ldp	x29, x30, [sp, #0x20]
               	ldr	x20, [sp], #0x30
               	ret

<check_param_U1>:
               	str	x20, [sp, #-0x80]!
               	stp	x29, x30, [sp, #0x70]
               	add	x29, sp, #0x70
               	mov	x20, x0
               	add	x0, sp, #0x40
               	stp	xzr, xzr, [x0]
               	stp	xzr, xzr, [x0, #0x10]
               	stp	xzr, xzr, [x0, #0x20]
               	mov	x1, #0x55               // =85
               	strb	w1, [sp, #0x41]
               	mov	x1, x20
               	add	x8, sp, #0x10
               	bl	<addr>
               	ldrb	w0, [sp, #0x10]
               	ldrb	w1, [sp, #0x11]
               	cmp	w0, w20
               	cset	x0, eq
               	cmp	w1, #0x55
               	csel	x0, x0, xzr, eq
               	ldp	x29, x30, [sp, #0x70]
               	ldr	x20, [sp], #0x80
               	ret

<local_U2>:
               	str	x20, [sp, #-0x30]!
               	stp	x29, x30, [sp, #0x20]
               	add	x29, sp, #0x20
               	mov	x20, x0
               	mov	x0, #0x55               // =85
               	strb	w0, [sp, #0x1a]
               	mov	x0, x20
               	bl	<addr>
               	and	x0, x0, #0xffff
               	strh	w0, [sp, #0x18]
               	add	x0, sp, #0x18
               	bl	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldrb	w0, [x0, #0x2]
               	cmp	w0, #0x55
               	mov	x1, #0x0                // =0
               	b.ne	<addr>
               	ldrh	w0, [sp, #0x18]
               	cmp	w0, w20
               	cset	x1, eq
               	mov	x0, x1
               	ldp	x29, x30, [sp, #0x20]
               	ldr	x20, [sp], #0x30
               	ret

<param_U2>:
               	str	x20, [sp, #-0x30]!
               	stp	x29, x30, [sp, #0x20]
               	add	x29, sp, #0x20
               	str	x8, [sp, #0x18]
               	mov	x20, x0
               	mov	x0, x1
               	bl	<addr>
               	and	x0, x0, #0xffff
               	strh	w0, [x20]
               	mov	x16, x20
               	ldr	x17, [sp, #0x18]
               	ldp	x0, x1, [x16]
               	stp	x0, x1, [x17]
               	ldp	x0, x1, [x16, #0x10]
               	stp	x0, x1, [x17, #0x10]
               	ldp	x0, x1, [x16, #0x20]
               	stp	x0, x1, [x17, #0x20]
               	mov	x0, x17
               	ldp	x29, x30, [sp, #0x20]
               	ldr	x20, [sp], #0x30
               	ret

<check_param_U2>:
               	str	x20, [sp, #-0x80]!
               	stp	x29, x30, [sp, #0x70]
               	add	x29, sp, #0x70
               	mov	x20, x0
               	add	x0, sp, #0x40
               	stp	xzr, xzr, [x0]
               	stp	xzr, xzr, [x0, #0x10]
               	stp	xzr, xzr, [x0, #0x20]
               	mov	x1, #0x55               // =85
               	strb	w1, [sp, #0x42]
               	mov	x1, x20
               	add	x8, sp, #0x10
               	bl	<addr>
               	ldrh	w0, [sp, #0x10]
               	ldrb	w1, [sp, #0x12]
               	cmp	w0, w20
               	cset	x0, eq
               	cmp	w1, #0x55
               	csel	x0, x0, xzr, eq
               	ldp	x29, x30, [sp, #0x70]
               	ldr	x20, [sp], #0x80
               	ret

<local_U3>:
               	str	x20, [sp, #-0x30]!
               	stp	x29, x30, [sp, #0x20]
               	add	x29, sp, #0x20
               	mov	x20, x0
               	mov	x0, #0x55               // =85
               	strb	w0, [sp, #0x1b]
               	mov	x0, x20
               	bl	<addr>
               	strh	w0, [sp, #0x18]
               	lsr	x0, x0, #16
               	strb	w0, [sp, #0x1a]
               	add	x0, sp, #0x18
               	bl	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldrb	w0, [x0, #0x3]
               	cmp	w0, #0x55
               	mov	x1, #0x0                // =0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x18]
               	cmp	w0, w20
               	cset	x1, eq
               	mov	x0, x1
               	ldp	x29, x30, [sp, #0x20]
               	ldr	x20, [sp], #0x30
               	ret

<param_U3>:
               	str	x20, [sp, #-0x30]!
               	stp	x29, x30, [sp, #0x20]
               	add	x29, sp, #0x20
               	str	x8, [sp, #0x18]
               	mov	x20, x0
               	mov	x0, x1
               	bl	<addr>
               	strh	w0, [x20]
               	lsr	x0, x0, #16
               	strb	w0, [x20, #0x2]
               	mov	x16, x20
               	ldr	x17, [sp, #0x18]
               	ldp	x0, x1, [x16]
               	stp	x0, x1, [x17]
               	ldp	x0, x1, [x16, #0x10]
               	stp	x0, x1, [x17, #0x10]
               	ldp	x0, x1, [x16, #0x20]
               	stp	x0, x1, [x17, #0x20]
               	mov	x0, x17
               	ldp	x29, x30, [sp, #0x20]
               	ldr	x20, [sp], #0x30
               	ret

<check_param_U3>:
               	str	x20, [sp, #-0x80]!
               	stp	x29, x30, [sp, #0x70]
               	add	x29, sp, #0x70
               	mov	x20, x0
               	add	x0, sp, #0x40
               	stp	xzr, xzr, [x0]
               	stp	xzr, xzr, [x0, #0x10]
               	stp	xzr, xzr, [x0, #0x20]
               	mov	x1, #0x55               // =85
               	strb	w1, [sp, #0x43]
               	mov	x1, x20
               	add	x8, sp, #0x10
               	bl	<addr>
               	ldrb	w0, [sp, #0x10]
               	ldrb	w1, [sp, #0x13]
               	cmp	w0, w20
               	cset	x0, eq
               	cmp	w1, #0x55
               	csel	x0, x0, xzr, eq
               	ldp	x29, x30, [sp, #0x70]
               	ldr	x20, [sp], #0x80
               	ret

<local_B4>:
               	str	x20, [sp, #-0x30]!
               	stp	x29, x30, [sp, #0x20]
               	add	x29, sp, #0x20
               	mov	x20, x0
               	mov	x0, #0x55               // =85
               	strb	w0, [sp, #0x1c]
               	mov	x0, x20
               	bl	<addr>
               	str	w0, [sp, #0x18]
               	add	x0, sp, #0x18
               	bl	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldrb	w0, [x0, #0x4]
               	cmp	w0, #0x55
               	mov	x1, #0x0                // =0
               	b.ne	<addr>
               	ldr	w0, [sp, #0x18]
               	and	x0, x0, #0xfffff
               	cmp	w0, w20
               	cset	x1, eq
               	mov	x0, x1
               	ldp	x29, x30, [sp, #0x20]
               	ldr	x20, [sp], #0x30
               	ret

<param_B4>:
               	str	x20, [sp, #-0x30]!
               	stp	x29, x30, [sp, #0x20]
               	add	x29, sp, #0x20
               	str	x8, [sp, #0x18]
               	mov	x20, x0
               	mov	x0, x1
               	bl	<addr>
               	str	w0, [x20]
               	mov	x16, x20
               	ldr	x17, [sp, #0x18]
               	ldp	x0, x1, [x16]
               	stp	x0, x1, [x17]
               	ldp	x0, x1, [x16, #0x10]
               	stp	x0, x1, [x17, #0x10]
               	ldp	x0, x1, [x16, #0x20]
               	stp	x0, x1, [x17, #0x20]
               	mov	x0, x17
               	ldp	x29, x30, [sp, #0x20]
               	ldr	x20, [sp], #0x30
               	ret

<check_param_B4>:
               	str	x20, [sp, #-0x80]!
               	stp	x29, x30, [sp, #0x70]
               	add	x29, sp, #0x70
               	mov	x20, x0
               	add	x0, sp, #0x40
               	stp	xzr, xzr, [x0]
               	stp	xzr, xzr, [x0, #0x10]
               	stp	xzr, xzr, [x0, #0x20]
               	mov	x1, #0x55               // =85
               	strb	w1, [sp, #0x44]
               	mov	x1, x20
               	add	x8, sp, #0x10
               	bl	<addr>
               	ldr	w0, [sp, #0x10]
               	ldrb	w1, [sp, #0x14]
               	and	x0, x0, #0xfffff
               	cmp	w0, w20
               	cset	x0, eq
               	cmp	w1, #0x55
               	csel	x0, x0, xzr, eq
               	ldp	x29, x30, [sp, #0x70]
               	ldr	x20, [sp], #0x80
               	ret

<local_U5>:
               	str	x20, [sp, #-0x30]!
               	stp	x29, x30, [sp, #0x20]
               	add	x29, sp, #0x20
               	mov	x20, x0
               	mov	x0, #0x55               // =85
               	strb	w0, [sp, #0x1d]
               	mov	x0, x20
               	bl	<addr>
               	str	w0, [sp, #0x18]
               	lsr	x0, x0, #32
               	strb	w0, [sp, #0x1c]
               	add	x0, sp, #0x18
               	bl	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldrb	w0, [x0, #0x5]
               	cmp	w0, #0x55
               	mov	x1, #0x0                // =0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x18]
               	cmp	w0, w20
               	cset	x1, eq
               	mov	x0, x1
               	ldp	x29, x30, [sp, #0x20]
               	ldr	x20, [sp], #0x30
               	ret

<param_U5>:
               	str	x20, [sp, #-0x30]!
               	stp	x29, x30, [sp, #0x20]
               	add	x29, sp, #0x20
               	str	x8, [sp, #0x18]
               	mov	x20, x0
               	mov	x0, x1
               	bl	<addr>
               	str	w0, [x20]
               	lsr	x0, x0, #32
               	strb	w0, [x20, #0x4]
               	mov	x16, x20
               	ldr	x17, [sp, #0x18]
               	ldp	x0, x1, [x16]
               	stp	x0, x1, [x17]
               	ldp	x0, x1, [x16, #0x10]
               	stp	x0, x1, [x17, #0x10]
               	ldp	x0, x1, [x16, #0x20]
               	stp	x0, x1, [x17, #0x20]
               	mov	x0, x17
               	ldp	x29, x30, [sp, #0x20]
               	ldr	x20, [sp], #0x30
               	ret

<check_param_U5>:
               	str	x20, [sp, #-0x80]!
               	stp	x29, x30, [sp, #0x70]
               	add	x29, sp, #0x70
               	mov	x20, x0
               	add	x0, sp, #0x40
               	stp	xzr, xzr, [x0]
               	stp	xzr, xzr, [x0, #0x10]
               	stp	xzr, xzr, [x0, #0x20]
               	mov	x1, #0x55               // =85
               	strb	w1, [sp, #0x45]
               	mov	x1, x20
               	add	x8, sp, #0x10
               	bl	<addr>
               	ldrb	w0, [sp, #0x10]
               	ldrb	w1, [sp, #0x15]
               	cmp	w0, w20
               	cset	x0, eq
               	cmp	w1, #0x55
               	csel	x0, x0, xzr, eq
               	ldp	x29, x30, [sp, #0x70]
               	ldr	x20, [sp], #0x80
               	ret

<local_U6>:
               	str	x20, [sp, #-0x30]!
               	stp	x29, x30, [sp, #0x20]
               	add	x29, sp, #0x20
               	mov	x20, x0
               	mov	x0, #0x55               // =85
               	strb	w0, [sp, #0x1e]
               	mov	x0, x20
               	bl	<addr>
               	str	w0, [sp, #0x18]
               	lsr	x0, x0, #32
               	strh	w0, [sp, #0x1c]
               	add	x0, sp, #0x18
               	bl	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldrb	w0, [x0, #0x6]
               	cmp	w0, #0x55
               	mov	x1, #0x0                // =0
               	b.ne	<addr>
               	ldrh	w0, [sp, #0x18]
               	cmp	w0, w20
               	cset	x1, eq
               	mov	x0, x1
               	ldp	x29, x30, [sp, #0x20]
               	ldr	x20, [sp], #0x30
               	ret

<param_U6>:
               	str	x20, [sp, #-0x30]!
               	stp	x29, x30, [sp, #0x20]
               	add	x29, sp, #0x20
               	str	x8, [sp, #0x18]
               	mov	x20, x0
               	mov	x0, x1
               	bl	<addr>
               	str	w0, [x20]
               	lsr	x0, x0, #32
               	strh	w0, [x20, #0x4]
               	mov	x16, x20
               	ldr	x17, [sp, #0x18]
               	ldp	x0, x1, [x16]
               	stp	x0, x1, [x17]
               	ldp	x0, x1, [x16, #0x10]
               	stp	x0, x1, [x17, #0x10]
               	ldp	x0, x1, [x16, #0x20]
               	stp	x0, x1, [x17, #0x20]
               	mov	x0, x17
               	ldp	x29, x30, [sp, #0x20]
               	ldr	x20, [sp], #0x30
               	ret

<check_param_U6>:
               	str	x20, [sp, #-0x80]!
               	stp	x29, x30, [sp, #0x70]
               	add	x29, sp, #0x70
               	mov	x20, x0
               	add	x0, sp, #0x40
               	stp	xzr, xzr, [x0]
               	stp	xzr, xzr, [x0, #0x10]
               	stp	xzr, xzr, [x0, #0x20]
               	mov	x1, #0x55               // =85
               	strb	w1, [sp, #0x46]
               	mov	x1, x20
               	add	x8, sp, #0x10
               	bl	<addr>
               	ldrh	w0, [sp, #0x10]
               	ldrb	w1, [sp, #0x16]
               	cmp	w0, w20
               	cset	x0, eq
               	cmp	w1, #0x55
               	csel	x0, x0, xzr, eq
               	ldp	x29, x30, [sp, #0x70]
               	ldr	x20, [sp], #0x80
               	ret

<local_U7>:
               	str	x20, [sp, #-0x30]!
               	stp	x29, x30, [sp, #0x20]
               	add	x29, sp, #0x20
               	mov	x20, x0
               	mov	x0, #0x55               // =85
               	strb	w0, [sp, #0x1f]
               	mov	x0, x20
               	bl	<addr>
               	str	w0, [sp, #0x18]
               	lsr	x1, x0, #32
               	strh	w1, [sp, #0x1c]
               	lsr	x0, x0, #48
               	strb	w0, [sp, #0x1e]
               	add	x0, sp, #0x18
               	bl	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldrb	w0, [x0, #0x7]
               	cmp	w0, #0x55
               	mov	x1, #0x0                // =0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x18]
               	cmp	w0, w20
               	cset	x1, eq
               	mov	x0, x1
               	ldp	x29, x30, [sp, #0x20]
               	ldr	x20, [sp], #0x30
               	ret

<param_U7>:
               	str	x20, [sp, #-0x30]!
               	stp	x29, x30, [sp, #0x20]
               	add	x29, sp, #0x20
               	str	x8, [sp, #0x18]
               	mov	x20, x0
               	mov	x0, x1
               	bl	<addr>
               	str	w0, [x20]
               	lsr	x1, x0, #32
               	strh	w1, [x20, #0x4]
               	lsr	x0, x0, #48
               	strb	w0, [x20, #0x6]
               	mov	x16, x20
               	ldr	x17, [sp, #0x18]
               	ldp	x0, x1, [x16]
               	stp	x0, x1, [x17]
               	ldp	x0, x1, [x16, #0x10]
               	stp	x0, x1, [x17, #0x10]
               	ldp	x0, x1, [x16, #0x20]
               	stp	x0, x1, [x17, #0x20]
               	mov	x0, x17
               	ldp	x29, x30, [sp, #0x20]
               	ldr	x20, [sp], #0x30
               	ret

<check_param_U7>:
               	str	x20, [sp, #-0x80]!
               	stp	x29, x30, [sp, #0x70]
               	add	x29, sp, #0x70
               	mov	x20, x0
               	add	x0, sp, #0x40
               	stp	xzr, xzr, [x0]
               	stp	xzr, xzr, [x0, #0x10]
               	stp	xzr, xzr, [x0, #0x20]
               	mov	x1, #0x55               // =85
               	strb	w1, [sp, #0x47]
               	mov	x1, x20
               	add	x8, sp, #0x10
               	bl	<addr>
               	ldrb	w0, [sp, #0x10]
               	ldrb	w1, [sp, #0x17]
               	cmp	w0, w20
               	cset	x0, eq
               	cmp	w1, #0x55
               	csel	x0, x0, xzr, eq
               	ldp	x29, x30, [sp, #0x70]
               	ldr	x20, [sp], #0x80
               	ret

<local_U12>:
               	str	x20, [sp, #-0x30]!
               	stp	x29, x30, [sp, #0x20]
               	add	x29, sp, #0x20
               	mov	x20, x0
               	mov	x0, #0x55               // =85
               	strb	w0, [sp, #0x1c]
               	mov	x0, x20
               	bl	<addr>
               	str	x0, [sp, #0x10]
               	str	w1, [sp, #0x18]
               	add	x0, sp, #0x10
               	bl	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldrb	w0, [x0, #0xc]
               	cmp	w0, #0x55
               	mov	x1, #0x0                // =0
               	b.ne	<addr>
               	ldrsw	x0, [sp, #0x10]
               	cmp	w0, w20
               	cset	x1, eq
               	mov	x0, x1
               	ldp	x29, x30, [sp, #0x20]
               	ldr	x20, [sp], #0x30
               	ret

<param_U12>:
               	str	x20, [sp, #-0x30]!
               	stp	x29, x30, [sp, #0x20]
               	add	x29, sp, #0x20
               	str	x8, [sp, #0x18]
               	mov	x20, x0
               	mov	x0, x1
               	bl	<addr>
               	str	x0, [x20]
               	str	w1, [x20, #0x8]
               	mov	x16, x20
               	ldr	x17, [sp, #0x18]
               	ldp	x0, x1, [x16]
               	stp	x0, x1, [x17]
               	ldp	x0, x1, [x16, #0x10]
               	stp	x0, x1, [x17, #0x10]
               	ldp	x0, x1, [x16, #0x20]
               	stp	x0, x1, [x17, #0x20]
               	ldr	x0, [x16, #0x30]
               	str	x0, [x17, #0x30]
               	mov	x0, x17
               	ldp	x29, x30, [sp, #0x20]
               	ldr	x20, [sp], #0x30
               	ret

<check_param_U12>:
               	str	x20, [sp, #-0x90]!
               	stp	x29, x30, [sp, #0x80]
               	add	x29, sp, #0x80
               	mov	x20, x0
               	add	x0, sp, #0x48
               	stp	xzr, xzr, [x0]
               	stp	xzr, xzr, [x0, #0x10]
               	stp	xzr, xzr, [x0, #0x20]
               	str	xzr, [x0, #0x30]
               	mov	x1, #0x55               // =85
               	strb	w1, [sp, #0x54]
               	mov	x1, x20
               	add	x8, sp, #0x10
               	bl	<addr>
               	ldr	w0, [sp, #0x10]
               	ldrb	w1, [sp, #0x1c]
               	cmp	w0, w20
               	cset	x0, eq
               	cmp	w1, #0x55
               	csel	x0, x0, xzr, eq
               	ldp	x29, x30, [sp, #0x80]
               	ldr	x20, [sp], #0x90
               	ret

<local_F3>:
               	str	x20, [sp, #-0x30]!
               	stp	x29, x30, [sp, #0x20]
               	add	x29, sp, #0x20
               	sxtw	x20, w0
               	mov	x0, #0x55               // =85
               	strb	w0, [sp, #0x1c]
               	mov	x0, x20
               	bl	<addr>
               	str	s0, [sp, #0x10]
               	str	s1, [sp, #0x14]
               	str	s2, [sp, #0x18]
               	add	x0, sp, #0x10
               	bl	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldrb	w0, [x0, #0xc]
               	cmp	w0, #0x55
               	mov	x1, #0x0                // =0
               	b.ne	<addr>
               	ldr	s0, [sp, #0x10]
               	fcvtzs	x0, s0
               	cmp	x0, x20
               	cset	x1, eq
               	mov	x0, x1
               	ldp	x29, x30, [sp, #0x20]
               	ldr	x20, [sp], #0x30
               	ret

<param_F3>:
               	str	x20, [sp, #-0x30]!
               	stp	x29, x30, [sp, #0x20]
               	add	x29, sp, #0x20
               	str	x8, [sp, #0x18]
               	mov	x20, x0
               	mov	x0, x1
               	bl	<addr>
               	str	s0, [x20]
               	str	s1, [x20, #0x4]
               	str	s2, [x20, #0x8]
               	mov	x16, x20
               	ldr	x17, [sp, #0x18]
               	ldp	x0, x1, [x16]
               	stp	x0, x1, [x17]
               	ldp	x0, x1, [x16, #0x10]
               	stp	x0, x1, [x17, #0x10]
               	ldp	x0, x1, [x16, #0x20]
               	stp	x0, x1, [x17, #0x20]
               	ldr	x0, [x16, #0x30]
               	str	x0, [x17, #0x30]
               	mov	x0, x17
               	ldp	x29, x30, [sp, #0x20]
               	ldr	x20, [sp], #0x30
               	ret

<check_param_F3>:
               	str	x20, [sp, #-0x90]!
               	stp	x29, x30, [sp, #0x80]
               	add	x29, sp, #0x80
               	sxtw	x20, w0
               	add	x0, sp, #0x48
               	stp	xzr, xzr, [x0]
               	stp	xzr, xzr, [x0, #0x10]
               	stp	xzr, xzr, [x0, #0x20]
               	str	xzr, [x0, #0x30]
               	mov	x1, #0x55               // =85
               	strb	w1, [sp, #0x54]
               	mov	x1, x20
               	add	x8, sp, #0x10
               	bl	<addr>
               	ldrb	w0, [sp, #0x1c]
               	cmp	w0, #0x55
               	mov	x1, #0x0                // =0
               	b.ne	<addr>
               	ldr	s0, [sp, #0x10]
               	fcvtzs	x0, s0
               	cmp	x0, x20
               	cset	x1, eq
               	mov	x0, x1
               	ldp	x29, x30, [sp, #0x80]
               	ldr	x20, [sp], #0x90
               	ret

<local_FI>:
               	str	x20, [sp, #-0x30]!
               	stp	x29, x30, [sp, #0x20]
               	add	x29, sp, #0x20
               	sxtw	x20, w0
               	mov	x0, #0x55               // =85
               	strb	w0, [sp, #0x1c]
               	mov	x0, x20
               	bl	<addr>
               	str	x0, [sp, #0x10]
               	strb	w1, [sp, #0x18]
               	lsr	x0, x1, #8
               	strb	w0, [sp, #0x19]
               	lsr	x0, x1, #16
               	strh	w0, [sp, #0x1a]
               	add	x0, sp, #0x10
               	bl	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldrb	w0, [x0, #0xc]
               	cmp	w0, #0x55
               	mov	x1, #0x0                // =0
               	b.ne	<addr>
               	ldr	s0, [sp, #0x10]
               	fcvtzs	x0, s0
               	cmp	x0, x20
               	cset	x1, eq
               	mov	x0, x1
               	ldp	x29, x30, [sp, #0x20]
               	ldr	x20, [sp], #0x30
               	ret

<param_FI>:
               	str	x20, [sp, #-0x30]!
               	stp	x29, x30, [sp, #0x20]
               	add	x29, sp, #0x20
               	str	x8, [sp, #0x18]
               	mov	x20, x0
               	mov	x0, x1
               	bl	<addr>
               	str	x0, [x20]
               	strb	w1, [x20, #0x8]
               	lsr	x0, x1, #8
               	strb	w0, [x20, #0x9]
               	lsr	x0, x1, #16
               	strh	w0, [x20, #0xa]
               	mov	x16, x20
               	ldr	x17, [sp, #0x18]
               	ldp	x0, x1, [x16]
               	stp	x0, x1, [x17]
               	ldp	x0, x1, [x16, #0x10]
               	stp	x0, x1, [x17, #0x10]
               	ldp	x0, x1, [x16, #0x20]
               	stp	x0, x1, [x17, #0x20]
               	ldr	x0, [x16, #0x30]
               	str	x0, [x17, #0x30]
               	mov	x0, x17
               	ldp	x29, x30, [sp, #0x20]
               	ldr	x20, [sp], #0x30
               	ret

<check_param_FI>:
               	str	x20, [sp, #-0x90]!
               	stp	x29, x30, [sp, #0x80]
               	add	x29, sp, #0x80
               	sxtw	x20, w0
               	add	x0, sp, #0x48
               	stp	xzr, xzr, [x0]
               	stp	xzr, xzr, [x0, #0x10]
               	stp	xzr, xzr, [x0, #0x20]
               	str	xzr, [x0, #0x30]
               	mov	x1, #0x55               // =85
               	strb	w1, [sp, #0x54]
               	mov	x1, x20
               	add	x8, sp, #0x10
               	bl	<addr>
               	ldrb	w0, [sp, #0x1c]
               	cmp	w0, #0x55
               	mov	x1, #0x0                // =0
               	b.ne	<addr>
               	ldr	s0, [sp, #0x10]
               	fcvtzs	x0, s0
               	cmp	x0, x20
               	cset	x1, eq
               	mov	x0, x1
               	ldp	x29, x30, [sp, #0x80]
               	ldr	x20, [sp], #0x90
               	ret

<main>:
               	str	x20, [sp, #-0xc0]!
               	stp	x29, x30, [sp, #0xb0]
               	add	x29, sp, #0xb0
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	str	x0, [sp, #0x10]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	str	x0, [sp, #0x18]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	str	x0, [sp, #0x20]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	str	x0, [sp, #0x28]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	str	x0, [sp, #0x30]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	str	x0, [sp, #0x38]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	str	x0, [sp, #0x40]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	str	x0, [sp, #0x48]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	str	x0, [sp, #0x50]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	str	x0, [sp, #0x58]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	str	x0, [sp, #0x60]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	str	x0, [sp, #0x68]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	str	x0, [sp, #0x70]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	str	x0, [sp, #0x78]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	str	x0, [sp, #0x80]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	str	x0, [sp, #0x88]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	str	x0, [sp, #0x90]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	str	x0, [sp, #0x98]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	str	x0, [sp, #0xa0]
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	str	x0, [sp, #0xa8]
               	mov	x20, #0x0               // =0
               	add	x0, sp, #0x10
               	ldr	x1, [x0, x20, lsl #3]
               	mov	x0, #0x27               // =39
               	blr	x1
               	cbz	w0, <addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0x14
               	b.lo	<addr>
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0xb0]
               	ldr	x20, [sp], #0xc0
               	ret
               	add	x0, x20, #0x1
               	ldp	x29, x30, [sp, #0xb0]
               	ldr	x20, [sp], #0xc0
               	ret
