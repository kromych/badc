
ssa_bail_fixup_rollback.aarch64:	file format elf64-littleaarch64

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

<core>:
               	mov	x1, #0x4d               // =77
               	strb	w1, [x0]
               	ret

<stream_xor>:
               	stp	x20, x21, [sp, #-0x90]!
               	stp	x22, x23, [sp, #0x10]
               	str	x24, [sp, #0x20]
               	stp	x29, x30, [sp, #0x80]
               	add	x29, sp, #0x80
               	mov	x20, x0
               	mov	x0, #0x40               // =64
               	mov	x23, x4
               	stp	xzr, xzr, [sp, #0x30]
               	ldrb	w1, [x3]
               	strb	w1, [sp, #0x30]
               	ldrb	w1, [x3, #0x1]
               	strb	w1, [sp, #0x31]
               	ldrb	w1, [x3, #0x2]
               	strb	w1, [sp, #0x32]
               	ldrb	w1, [x3, #0x3]
               	strb	w1, [sp, #0x33]
               	ldrb	w1, [x3, #0x4]
               	strb	w1, [sp, #0x34]
               	ldrb	w1, [x3, #0x5]
               	strb	w1, [sp, #0x35]
               	ldrb	w1, [x3, #0x6]
               	strb	w1, [sp, #0x36]
               	ldrb	w1, [x3, #0x7]
               	strb	w1, [sp, #0x37]
               	mov	x1, #0x40               // =64
               	and	x22, x1, #0xfffffffffffffff0
               	add	x1, sp, #0x40
               	add	x24, x1, x22
               	add	x21, sp, #0x40
               	mov	x0, x21
               	mov	x2, x23
               	add	x1, sp, #0x30
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	bl	<addr>
               	mov	x1, #0x0                // =0
               	mov	x0, #0x40               // =64
               	cmp	w0, #0x20
               	b.lo	<addr>
               	add	x0, x20, x22
               	cmp	x0, x21
               	cset	x0, ls
               	cmp	x24, x20
               	cset	x2, ls
               	orr	x0, x0, x2
               	cbz	x0, <addr>
               	mov	x0, #0x0                // =0
               	add	x1, x21, x0
               	ldr	q0, [x1]
               	add	x2, x20, x0
               	str	q0, [x2]
               	ldr	q0, [x1, #0x10]
               	str	q0, [x2, #0x10]
               	add	x0, x0, #0x20
               	cmp	x0, x22
               	b.ne	<addr>
               	mov	x1, x22
               	cmp	w1, #0x40
               	b.hs	<addr>
               	ldrb	w0, [x21, x1]
               	strb	w0, [x20, x1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x40
               	b.lo	<addr>
               	mov	x0, #0x0                // =0
               	add	x20, x20, #0x40
               	cmp	w0, #0x40
               	b.hs	<addr>
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0x80]
               	ldr	x24, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x90
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x70
               	add	x0, sp, #0x8
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	ldr	x16, [x1]
               	str	x16, [x0]
               	mov	x1, #0x20               // =32
               	add	x2, sp, #0x10
               	mov	x0, #0x0                // =0
               	movi	v0.2d, #0000000000000000
               	mov	x3, #0x1                // =1
               	mov	v0.b[1], w3
               	mov	x3, #0x2                // =2
               	mov	v0.b[2], w3
               	mov	x3, #0x3                // =3
               	mov	v0.b[3], w3
               	mov	x3, #0x4                // =4
               	mov	v0.b[4], w3
               	mov	x3, #0x5                // =5
               	mov	v0.b[5], w3
               	mov	x3, #0x6                // =6
               	mov	v0.b[6], w3
               	mov	x3, #0x7                // =7
               	mov	v0.b[7], w3
               	mov	x3, #0x8                // =8
               	mov	v0.b[8], w3
               	mov	x3, #0x9                // =9
               	mov	v0.b[9], w3
               	mov	x3, #0xa                // =10
               	mov	v0.b[10], w3
               	mov	x3, #0xb                // =11
               	mov	v0.b[11], w3
               	mov	x3, #0xc                // =12
               	mov	v0.b[12], w3
               	mov	x3, #0xd                // =13
               	mov	v0.b[13], w3
               	mov	x3, #0xe                // =14
               	mov	v0.b[14], w3
               	mov	x3, #0xf                // =15
               	mov	v0.b[15], w3
               	movi	v1.16b, #0x10
               	str	q0, [x2, x0]
               	add	v0.16b, v0.16b, v1.16b
               	add	x0, x0, #0x10
               	cmp	x0, x1
               	b.ne	<addr>
               	add	x0, sp, #0x30
               	mov	x1, #0x0                // =0
               	mov	x2, #0x40               // =64
               	add	x3, sp, #0x8
               	add	x4, sp, #0x10
               	bl	<addr>
               	ldrb	w0, [sp, #0x30]
               	cmp	w0, #0x4d
               	mov	x17, #0x1               // =1
               	csel	x0, xzr, x17, eq
               	add	sp, sp, #0x70
               	ldp	x29, x30, [sp], #0x10
               	ret
