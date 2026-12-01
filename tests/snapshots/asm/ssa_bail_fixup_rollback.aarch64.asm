
ssa_bail_fixup_rollback.aarch64:	file format elf64-littleaarch64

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

<stream_xor>:
               	stp	x20, x21, [sp, #-0x80]!
               	str	x22, [sp, #0x10]
               	stp	x29, x30, [sp, #0x70]
               	add	x29, sp, #0x70
               	mov	x20, x0
               	mov	x0, #0x40               // =64
               	mov	x22, x4
               	stur	xzr, [x29, #-0x50]
               	stur	xzr, [x29, #-0x48]
               	ldrb	w1, [x3]
               	sturb	w1, [x29, #-0x50]
               	ldrb	w1, [x3, #0x1]
               	sturb	w1, [x29, #-0x4f]
               	ldrb	w1, [x3, #0x2]
               	sturb	w1, [x29, #-0x4e]
               	ldrb	w1, [x3, #0x3]
               	sturb	w1, [x29, #-0x4d]
               	ldrb	w1, [x3, #0x4]
               	sturb	w1, [x29, #-0x4c]
               	ldrb	w1, [x3, #0x5]
               	sturb	w1, [x29, #-0x4b]
               	ldrb	w1, [x3, #0x6]
               	sturb	w1, [x29, #-0x4a]
               	ldrb	w1, [x3, #0x7]
               	sturb	w1, [x29, #-0x49]
               	sub	x21, x29, #0x40
               	mov	x0, x21
               	mov	x2, x22
               	sub	x1, x29, #0x50
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	bl	<addr>
               	mov	x1, #0x0                // =0
               	ldrb	w0, [x21, x1]
               	strb	w0, [x20, x1]
               	add	x0, x1, #0x1
               	ldrb	w2, [x21, x0]
               	strb	w2, [x20, x0]
               	add	x0, x1, #0x2
               	ldrb	w2, [x21, x0]
               	strb	w2, [x20, x0]
               	add	x0, x1, #0x3
               	ldrb	w2, [x21, x0]
               	strb	w2, [x20, x0]
               	add	x1, x1, #0x4
               	cmp	w1, #0x40
               	b.lo	<addr>
               	mov	x0, #0x0                // =0
               	add	x20, x20, #0x40
               	cmp	w0, #0x40
               	b.hs	<addr>
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0x70]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x80
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x70
               	sub	x0, x29, #0x68
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	ldr	x16, [x1]
               	str	x16, [x0]
               	mov	x0, #0x0                // =0
               	sub	x1, x29, #0x60
               	strb	w0, [x1, x0]
               	add	x2, x0, #0x1
               	strb	w2, [x1, x2]
               	add	x2, x0, #0x2
               	strb	w2, [x1, x2]
               	add	x2, x0, #0x3
               	strb	w2, [x1, x2]
               	add	x0, x0, #0x4
               	cmp	w0, #0x20
               	b.lt	<addr>
               	sub	x0, x29, #0x40
               	mov	x1, #0x0                // =0
               	mov	x2, #0x40               // =64
               	sub	x3, x29, #0x68
               	sub	x4, x29, #0x60
               	bl	<addr>
               	ldurb	w0, [x29, #-0x40]
               	cmp	w0, #0x4d
               	mov	x17, #0x1               // =1
               	csel	x0, xzr, x17, eq
               	add	sp, sp, #0x70
               	ldp	x29, x30, [sp], #0x10
               	ret
