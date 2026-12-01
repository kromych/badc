
param_reg_swap.aarch64:	file format elf64-littleaarch64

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

<core>:
               	mov	x1, #0x4d               // =77
               	strb	w1, [x0]
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x40
               	mov	x0, #0x100              // =256
               	movk	x0, #0x302, lsl #16
               	stur	w0, [x29, #-0x30]
               	mov	x0, #0x504              // =1284
               	movk	x0, #0x706, lsl #16
               	stur	w0, [x29, #-0x2c]
               	mov	x0, #0x908              // =2312
               	movk	x0, #0xb0a, lsl #16
               	stur	w0, [x29, #-0x28]
               	mov	x0, #0xd0c              // =3340
               	movk	x0, #0xf0e, lsl #16
               	stur	w0, [x29, #-0x24]
               	mov	x1, #0x20               // =32
               	sub	x2, x29, #0x20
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
               	add	x3, x2, x0
               	str	q0, [x3]
               	add	v0.16b, v0.16b, v1.16b
               	add	x0, x0, #0x10
               	cmp	x0, x1
               	b.ne	<addr>
               	sub	x0, x29, #0x38
               	sub	x1, x29, #0x30
               	sub	x2, x29, #0x20
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	bl	<addr>
               	ldurb	w0, [x29, #-0x38]
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
