
indirect_call_through_global_fn_ptr.aarch64:	file format elf64-littleaarch64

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

<do_add>:
               	add	x1, x1, x2
               	str	w1, [x0]
               	mov	x0, #0x0                // =0
               	ret

<driver>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	adrp	x0, <page>
               	mov	x1, #0x7                // =7
               	str	w1, [x0, #0x34]
               	adrp	x1, <page>
               	mov	x2, #0x23               // =35
               	str	w2, [x1, #0x38]
               	ldrsw	x1, [x0, #0x34]
               	adrp	x0, <page>
               	ldr	x3, [x0, #0x10]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	blr	x3
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x30]
               	ldp	x29, x30, [sp], #0x10
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	adrp	x0, <page>
               	mov	x1, #0x7                // =7
               	str	w1, [x0, #0x34]
               	adrp	x1, <page>
               	mov	x2, #0x23               // =35
               	str	w2, [x1, #0x38]
               	ldrsw	x1, [x0, #0x34]
               	adrp	x0, <page>
               	ldr	x3, [x0, #0x10]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	blr	x3
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x30]
               	ldp	x29, x30, [sp], #0x10
               	ret
