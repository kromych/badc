
gcc_vector_bitwise_ops.aarch64:	file format elf64-littleaarch64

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

<same16>:
               	umov	w1, v0.b[0]
               	ldrb	w2, [x0]
               	cmp	x1, x2
               	b.eq	<addr>
               	mov	x0, #0x0                // =0
               	ret
               	umov	w1, v0.b[1]
               	ldrb	w2, [x0, #0x1]
               	cmp	x1, x2
               	b.ne	<addr>
               	umov	w1, v0.b[2]
               	ldrb	w2, [x0, #0x2]
               	cmp	x1, x2
               	b.ne	<addr>
               	umov	w1, v0.b[3]
               	ldrb	w2, [x0, #0x3]
               	cmp	x1, x2
               	b.ne	<addr>
               	umov	w1, v0.b[4]
               	ldrb	w2, [x0, #0x4]
               	cmp	x1, x2
               	b.ne	<addr>
               	umov	w1, v0.b[5]
               	ldrb	w2, [x0, #0x5]
               	cmp	x1, x2
               	b.ne	<addr>
               	umov	w1, v0.b[6]
               	ldrb	w2, [x0, #0x6]
               	cmp	x1, x2
               	b.ne	<addr>
               	umov	w1, v0.b[7]
               	ldrb	w2, [x0, #0x7]
               	cmp	x1, x2
               	b.ne	<addr>
               	umov	w1, v0.b[8]
               	ldrb	w2, [x0, #0x8]
               	cmp	x1, x2
               	b.ne	<addr>
               	umov	w1, v0.b[9]
               	ldrb	w2, [x0, #0x9]
               	cmp	x1, x2
               	b.ne	<addr>
               	umov	w1, v0.b[10]
               	ldrb	w2, [x0, #0xa]
               	cmp	x1, x2
               	b.ne	<addr>
               	umov	w1, v0.b[11]
               	ldrb	w2, [x0, #0xb]
               	cmp	x1, x2
               	b.ne	<addr>
               	umov	w1, v0.b[12]
               	ldrb	w2, [x0, #0xc]
               	cmp	x1, x2
               	b.ne	<addr>
               	umov	w1, v0.b[13]
               	ldrb	w2, [x0, #0xd]
               	cmp	x1, x2
               	b.ne	<addr>
               	umov	w1, v0.b[14]
               	ldrb	w2, [x0, #0xe]
               	cmp	x1, x2
               	b.ne	<addr>
               	umov	w1, v0.b[15]
               	ldrb	w0, [x0, #0xf]
               	cmp	x1, x0
               	b.ne	<addr>
               	mov	x0, #0x1                // =1
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x70
               	mov	x1, sp
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	add	x2, sp, #0x10
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	mov	x0, #0x0                // =0
               	add	x3, sp, #0x40
               	add	x4, sp, #0x50
               	add	x5, sp, #0x60
               	ldrb	w6, [x1, x0]
               	ldrb	w7, [x2, x0]
               	eor	x6, x6, x7
               	strb	w6, [x3, x0]
               	ldrb	w6, [x1, x0]
               	ldrb	w7, [x2, x0]
               	and	x6, x6, x7
               	strb	w6, [x4, x0]
               	ldrb	w6, [x1, x0]
               	ldrb	w7, [x2, x0]
               	orr	x6, x6, x7
               	strb	w6, [x5, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x10]
               	eor	v0.16b, v0.16b, v1.16b
               	add	x7, sp, #0x20
               	str	q0, [sp, #0x20]
               	ldr	q0, [x7]
               	add	x0, sp, #0x40
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x70
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x10]
               	and	v0.16b, v0.16b, v1.16b
               	add	x7, sp, #0x20
               	str	q0, [sp, #0x20]
               	ldr	q0, [x7]
               	add	x0, sp, #0x50
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x70
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x10]
               	orr	v0.16b, v0.16b, v1.16b
               	add	x7, sp, #0x20
               	str	q0, [sp, #0x20]
               	ldr	q0, [x7]
               	add	x0, sp, #0x60
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x70
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	q1, [sp]
               	ldr	q0, [sp, #0x10]
               	eor	v1.16b, v1.16b, v0.16b
               	eor	v0.16b, v1.16b, v0.16b
               	add	x7, sp, #0x20
               	str	q0, [sp, #0x20]
               	ldr	q0, [x7]
               	mov	x0, sp
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0x70
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, sp
               	add	x7, sp, #0x20
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x7]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x10]
               	eor	v0.16b, v0.16b, v1.16b
               	str	q0, [sp, #0x20]
               	ldr	q0, [x7]
               	add	x0, sp, #0x40
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0x70
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x7, sp, #0x20
               	mov	x0, sp
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x7]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x10]
               	and	v0.16b, v0.16b, v1.16b
               	str	q0, [sp, #0x20]
               	ldr	q0, [x7]
               	add	x0, sp, #0x50
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, #0x6                // =6
               	add	sp, sp, #0x70
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x7, sp, #0x20
               	mov	x0, sp
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x7]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x10]
               	orr	v0.16b, v0.16b, v1.16b
               	str	q0, [sp, #0x20]
               	ldr	q0, [x7]
               	add	x0, sp, #0x60
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, #0x7                // =7
               	add	sp, sp, #0x70
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x10]
               	eor	v0.16b, v0.16b, v1.16b
               	add	x7, sp, #0x20
               	str	q0, [sp, #0x20]
               	ldr	q0, [x7]
               	add	x0, sp, #0x40
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, #0x8                // =8
               	add	sp, sp, #0x70
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x1, sp, #0x30
               	add	x2, sp, #0x10
               	mov	x0, #0x801              // =2049
               	mov	x3, #0xc7c8             // =51144
               	strh	w0, [sp, #0x30]
               	strh	w3, [sp, #0x10]
               	mov	x0, #0x160f             // =5647
               	mov	x3, #0xc5c6             // =50630
               	strh	w0, [sp, #0x32]
               	strh	w3, [sp, #0x12]
               	mov	x0, #0x241d             // =9245
               	mov	x3, #0xc3c4             // =50116
               	strh	w0, [sp, #0x34]
               	strh	w3, [sp, #0x14]
               	mov	x0, #0x322b             // =12843
               	mov	x3, #0xc1c2             // =49602
               	strh	w0, [sp, #0x36]
               	strh	w3, [sp, #0x16]
               	mov	x0, #0x4039             // =16441
               	mov	x3, #0xbfc0             // =49088
               	strh	w0, [sp, #0x38]
               	strh	w3, [sp, #0x18]
               	mov	x0, #0x4e47             // =20039
               	mov	x3, #0xbdbe             // =48574
               	strh	w0, [sp, #0x3a]
               	strh	w3, [sp, #0x1a]
               	mov	x0, #0x5c55             // =23637
               	mov	x3, #0xbbbc             // =48060
               	strh	w0, [sp, #0x3c]
               	strh	w3, [sp, #0x1c]
               	mov	x0, #0x6a63             // =27235
               	mov	x3, #0xb9ba             // =47546
               	strh	w0, [sp, #0x3e]
               	strh	w3, [sp, #0x1e]
               	add	x3, sp, #0x20
               	ldr	q0, [sp, #0x30]
               	ldr	q1, [sp, #0x10]
               	eor	v0.16b, v0.16b, v1.16b
               	str	q0, [sp, #0x20]
               	mov	x0, #0x0                // =0
               	ldrb	w4, [x3, x0]
               	ldrb	w5, [x1, x0]
               	ldrb	w6, [x2, x0]
               	eor	x5, x5, x6
               	cmp	w4, w5
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x70
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0xa                // =10
               	add	sp, sp, #0x70
               	ldp	x29, x30, [sp], #0x10
               	ret
