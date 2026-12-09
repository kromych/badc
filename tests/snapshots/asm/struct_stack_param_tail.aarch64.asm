
struct_stack_param_tail.aarch64:	file format elf64-littleaarch64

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

<sum20>:
               	ldr	s0, [x0]
               	ldr	s1, [x0, #0x4]
               	fadd	s0, s0, s1
               	ldr	s1, [x0, #0x8]
               	fadd	s0, s0, s1
               	ldr	s1, [x0, #0xc]
               	fadd	s0, s0, s1
               	ldr	s1, [x0, #0x10]
               	fadd	s0, s0, s1
               	ret

<sum_bytes>:
               	mov	x3, x0
               	mov	x0, #0x0                // =0
               	mov	x2, x0
               	cmp	w0, w1
               	b.ge	<addr>
               	add	x2, x2, x2, lsl #1
               	ldrb	w4, [x3, x0]
               	add	x2, x2, x4
               	add	x0, x0, #0x1
               	cmp	w0, w1
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<sum22>:
               	mov	x1, #0x16               // =22
               	b	<addr>

<sum23>:
               	mov	x1, #0x17               // =23
               	b	<addr>

<sum17>:
               	mov	x1, #0x11               // =17
               	b	<addr>

<main>:
               	stp	x20, x21, [sp, #-0xe0]!
               	stp	x29, x30, [sp, #0xd0]
               	add	x29, sp, #0xd0
               	add	x0, sp, #0x10
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	w16, [x1, #0x10]
               	str	w16, [x0, #0x10]
               	mov	x0, #0x0                // =0
               	add	x3, sp, #0x28
               	add	x1, sp, #0x40
               	add	x4, sp, #0x58
               	b	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x17
               	b.ge	<addr>
               	cmp	w0, #0x16
               	b.ge	<addr>
               	add	x2, x0, #0x1
               	strb	w2, [x3, x0]
               	lsl	x2, x0, #1
               	add	x2, x2, #0x1
               	strb	w2, [x1, x0]
               	cmp	w0, #0x11
               	b.ge	<addr>
               	mov	x2, #0x28               // =40
               	sub	x2, x2, x0
               	strb	w2, [x4, x0]
               	b	<addr>
               	add	x1, sp, #0x10
               	add	x0, sp, #0x70
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	w16, [x1, #0x10]
               	str	w16, [x0, #0x10]
               	bl	<addr>
               	fmov	s1, #15.00000000
               	fcmp	s0, s1
               	mov	x16, #0x1               // =1
               	csel	x20, x16, xzr, ne
               	add	x1, sp, #0x28
               	add	x0, sp, #0x88
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	w16, [x1, #0x10]
               	str	w16, [x0, #0x10]
               	ldrh	w16, [x1, #0x14]
               	strh	w16, [x0, #0x14]
               	bl	<addr>
               	mov	x21, x0
               	add	x0, sp, #0x28
               	mov	x1, #0x16               // =22
               	bl	<addr>
               	cmp	w21, w0
               	cinc	x20, x20, ne
               	add	x1, sp, #0x40
               	add	x0, sp, #0xa0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	w16, [x1, #0x10]
               	str	w16, [x0, #0x10]
               	ldrh	w16, [x1, #0x14]
               	strh	w16, [x0, #0x14]
               	ldrb	w16, [x1, #0x16]
               	strb	w16, [x0, #0x16]
               	bl	<addr>
               	mov	x21, x0
               	add	x0, sp, #0x40
               	mov	x1, #0x17               // =23
               	bl	<addr>
               	cmp	w21, w0
               	cinc	x20, x20, ne
               	add	x1, sp, #0x58
               	add	x0, sp, #0xb8
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldrb	w16, [x1, #0x10]
               	strb	w16, [x0, #0x10]
               	bl	<addr>
               	mov	x21, x0
               	add	x0, sp, #0x58
               	mov	x1, #0x11               // =17
               	bl	<addr>
               	cmp	w21, w0
               	cinc	x0, x20, ne
               	ldp	x29, x30, [sp, #0xd0]
               	ldp	x20, x21, [sp], #0xe0
               	ret
