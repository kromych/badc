
packed_member_declaration.aarch64:	file format elf64-littleaarch64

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
               	mov	x0, #0x0                // =0
               	mov	x1, #0x3                // =3
               	str	x1, [sp, #0x8]
               	ldr	w1, [sp, #0x8]
               	and	x1, x1, #0xfffffffff00000ff
               	mov	x17, #0x100             // =256
               	movk	x17, #0x800, lsl #16
               	orr	x1, x1, x17
               	str	w1, [sp, #0x8]
               	ldur	w1, [sp, #0xb]
               	and	x1, x1, #0xffffffffff00000f
               	orr	x1, x1, #0x7ffff0
               	stur	w1, [sp, #0xb]
               	mov	x1, #0x4                // =4
               	strb	w1, [sp, #0xe]
               	ldrb	w1, [sp, #0x8]
               	cmp	w1, #0x3
               	b.ne	<addr>
               	ldr	w1, [sp, #0x8]
               	sbfx	x1, x1, #8, #20
               	mov	x17, #-0x7ffff          // =-524287
               	cmp	w1, w17
               	b.ne	<addr>
               	ldur	w1, [sp, #0xb]
               	sbfx	x2, x1, #4, #20
               	mov	x17, #0x7ffff           // =524287
               	cmp	w2, w17
               	b.ne	<addr>
               	and	x1, x1, #0xffffffffff00000f
               	orr	x1, x1, #0xfffff0
               	stur	w1, [sp, #0xb]
               	ldr	w1, [sp, #0x8]
               	sbfx	x1, x1, #8, #20
               	mov	x17, #-0x7ffff          // =-524287
               	cmp	w1, w17
               	b.ne	<addr>
               	ldrb	w1, [sp, #0xe]
               	cmp	w1, #0x4
               	b.eq	<addr>
               	mov	x0, #0x17               // =23
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x16               // =22
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
