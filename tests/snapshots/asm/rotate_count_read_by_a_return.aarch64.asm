
rotate_count_read_by_a_return.aarch64:	file format elf64-littleaarch64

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

<rotate_left>:
               	mov	x2, x0
               	mov	x0, #0x20               // =32
               	sub	x0, x0, x1
               	adrp	x1, <page>
               	ror	w2, w2, w0
               	str	w2, [x1, #0x20]
               	ret

<main>:
               	stp	x20, x21, [sp, #-0x20]!
               	stp	x29, x30, [sp, #0x10]
               	add	x29, sp, #0x10
               	mov	x20, #0x1               // =1
               	mov	x0, #0x5678             // =22136
               	movk	x0, #0x1234, lsl #16
               	neg	x1, x20
               	ror	w21, w0, w1
               	mov	x1, x20
               	bl	<addr>
               	mov	x1, #0x20               // =32
               	sub	x1, x1, x20
               	cmp	x0, x1
               	b.ne	<addr>
               	adrp	x0, <page>
               	ldr	w0, [x0, #0x20]
               	cmp	w0, w21
               	b.ne	<addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0x20
               	b.lo	<addr>
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x20
               	ret
               	mov	x0, #0x2                // =2
               	ldp	x29, x30, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x20
               	ret
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x20
               	ret
