
ipa_const_param_after_fold.aarch64:	file format elf64-littleaarch64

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

<fill>:
               	adrp	x1, <page>
               	ldr	w1, [x1, #0x20]
               	add	x0, x1, x0
               	mov	w0, w0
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
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	str	w0, [x1, x0, lsl #2]
               	add	x2, x0, #0x1
               	str	w2, [x1, x2, lsl #2]
               	add	x2, x0, #0x2
               	str	w2, [x1, x2, lsl #2]
               	add	x2, x0, #0x3
               	str	w2, [x1, x2, lsl #2]
               	add	x0, x0, #0x4
               	cmp	w0, #0x40
               	b.lt	<addr>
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
