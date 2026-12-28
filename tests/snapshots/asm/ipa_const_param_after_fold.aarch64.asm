
ipa_const_param_after_fold.aarch64:	file format elf64-littleaarch64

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

<fill>:
               	adrp	x1, <page>
               	ldr	w1, [x1, #0x20]
               	add	w0, w1, w0
               	ret

<fill_first>:
               	cbz	x1, <addr>
               	mov	x1, #0x0                // =0
               	b	<addr>
               	mov	x0, #-0x16              // =-22
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x0, #0x0                // =0
               	mov	x16, #0x100000000       // =4294967296
               	dup	v0.2d, x16
               	mov	x2, #0x2                // =2
               	movk	x2, #0x3, lsl #32
               	mov	v0.d[1], x2
               	movi	v1.4s, #0x4
               	str	q0, [x1, x0]
               	add	v0.4s, v0.4s, v1.4s
               	add	x0, x0, #0x10
               	cmp	x0, #0x100
               	b.ne	<addr>
               	mov	x0, #0x5                // =5
               	mov	x1, #0x0                // =0
               	mov	x2, #0x0                // =0
               	bl	<addr>
               	cmp	x0, #0x5
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp], #0x10
               	ret
