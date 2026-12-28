
param_incoming_reg_clobber.aarch64:	file format elf64-littleaarch64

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
               	sub	sp, sp, #0x10
               	mov	x1, sp
               	mov	x0, #0x201              // =513
               	strh	w0, [sp]
               	mov	x0, #0x403              // =1027
               	strh	w0, [sp, #0x2]
               	mov	x0, #0x605              // =1541
               	strh	w0, [sp, #0x4]
               	mov	x0, #0x807              // =2055
               	mov	x2, #0x8                // =8
               	strh	w0, [sp, #0x6]
               	add	x0, sp, #0x8
               	add	x0, x0, #0x7
               	sub	x3, x2, #0x1
               	sub	x0, x0, #0x1
               	ldrb	w2, [x1], #0x1
               	strb	w2, [x0, #0x1]
               	mov	x2, x3
               	sub	x3, x2, #0x1
               	cbnz	w2, <addr>
               	mov	x0, #0x0                // =0
               	add	x2, sp, #0x8
               	ldrb	w1, [sp, #0x8]
               	cmp	w1, #0x8
               	b.eq	<addr>
               	add	x0, x0, #0xa
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	ldrb	w1, [sp, #0x9]
               	cmp	w1, #0x7
               	b.ne	<addr>
               	mov	x0, #0x2                // =2
               	ldrb	w1, [sp, #0xa]
               	cmp	w1, #0x6
               	b.ne	<addr>
               	mov	x0, #0x3                // =3
               	ldrb	w1, [sp, #0xb]
               	cmp	w1, #0x5
               	b.ne	<addr>
               	mov	x0, #0x4                // =4
               	ldrb	w1, [sp, #0xc]
               	cmp	w1, #0x4
               	b.ne	<addr>
               	mov	x0, #0x5                // =5
               	ldrb	w1, [sp, #0xd]
               	cmp	w1, #0x3
               	b.ne	<addr>
               	mov	x0, #0x6                // =6
               	ldrb	w1, [sp, #0xe]
               	cmp	w1, #0x2
               	b.ne	<addr>
               	mov	x0, #0x7                // =7
               	ldrb	w1, [sp, #0xf]
               	cmp	w1, #0x1
               	b.ne	<addr>
               	mov	x0, sp
               	mov	x1, #0x8                // =8
               	sub	x3, x1, #0x1
               	add	x2, x2, #0x1
               	ldrb	w1, [x0], #0x1
               	sturb	w1, [x2, #-0x1]
               	mov	x1, x3
               	sub	x3, x1, #0x1
               	cbnz	w1, <addr>
               	mov	x0, #0x0                // =0
               	ldrb	w1, [sp, #0x8]
               	cmp	w1, #0x1
               	b.eq	<addr>
               	add	x0, x0, #0x14
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, #0x1                // =1
               	ldrb	w2, [sp, #0x9]
               	cmp	w2, #0x2
               	b.eq	<addr>
               	mov	x0, x1
               	b	<addr>
               	mov	x1, #0x2                // =2
               	ldrb	w2, [sp, #0xa]
               	cmp	w2, #0x3
               	b.eq	<addr>
               	mov	x0, x1
               	b	<addr>
               	mov	x1, #0x3                // =3
               	ldrb	w2, [sp, #0xb]
               	cmp	w2, #0x4
               	b.eq	<addr>
               	mov	x0, x1
               	b	<addr>
               	mov	x1, #0x4                // =4
               	ldrb	w2, [sp, #0xc]
               	cmp	w2, #0x5
               	b.eq	<addr>
               	mov	x0, x1
               	b	<addr>
               	mov	x1, #0x5                // =5
               	ldrb	w2, [sp, #0xd]
               	cmp	w2, #0x6
               	b.eq	<addr>
               	mov	x0, x1
               	b	<addr>
               	mov	x1, #0x6                // =6
               	ldrb	w2, [sp, #0xe]
               	cmp	w2, #0x7
               	b.eq	<addr>
               	mov	x0, x1
               	b	<addr>
               	mov	x1, #0x7                // =7
               	ldrb	w2, [sp, #0xf]
               	cmp	w2, #0x8
               	b.eq	<addr>
               	mov	x0, x1
               	b	<addr>
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
