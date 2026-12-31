
function_alignment_attribute.aarch64:	file format elf64-littleaarch64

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
               	brk	#0x1
               	brk	#0x1
               	brk	#0x1
               	brk	#0x1
               	brk	#0x1
               	brk	#0x1
               	brk	#0x1
               	brk	#0x1
               	brk	#0x1
               	brk	#0x1
               	brk	#0x1
               	brk	#0x1
               	brk	#0x1
               	brk	#0x1
               	brk	#0x1
               	brk	#0x1
               	brk	#0x1
               	brk	#0x1
               	brk	#0x1
               	brk	#0x1
               	brk	#0x1
               	brk	#0x1
               	brk	#0x1
               	brk	#0x1

<first>:
               	mov	x0, #0x2                // =2
               	ret

<f64>:
               	mov	x0, #0x1                // =1
               	ret

<s128>:
               	add	x0, x0, #0x1
               	ret

<h>:
               	mov	x0, #0x3                // =3
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x30
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	str	x0, [sp, #0x18]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	str	x0, [sp, #0x20]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	str	x0, [sp, #0x28]
               	ldr	x0, [sp, #0x20]
               	and	x0, x0, #0x3f
               	cbnz	x0, <addr>
               	ldr	x0, [sp, #0x18]
               	and	x0, x0, #0x7f
               	cbnz	w0, <addr>
               	ldr	x0, [sp, #0x28]
               	and	x0, x0, #0x1f
               	cbz	x0, <addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	x1, [sp, #0x18]
               	mov	x0, #0x1                // =1
               	blr	x1
               	str	x0, [sp, #0x8]
               	ldr	x0, [sp, #0x20]
               	blr	x0
               	ldr	x16, [sp, #0x8]
               	add	x16, x16, x0
               	str	x16, [sp, #0x8]
               	ldr	x0, [sp, #0x28]
               	blr	x0
               	ldr	x16, [sp, #0x8]
               	add	x0, x16, x0
               	add	x0, x0, #0x2
               	cmp	w0, #0x8
               	mov	x17, #0x2               // =2
               	csel	x0, xzr, x17, eq
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
