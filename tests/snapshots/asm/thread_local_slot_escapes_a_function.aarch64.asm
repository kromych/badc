
thread_local_slot_escapes_a_function.aarch64:	file format elf64-littleaarch64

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

<twice>:
               	lsl	x0, x0, #1
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	mrs	x0, TPIDR_EL0
               	add	x0, x0, #0x0, lsl #12   // =0x0
               	add	x0, x0, #0x10
               	ldr	x1, [x0]
               	mov	x0, #0x7                // =7
               	blr	x1
               	cmp	w0, #0xe
               	mov	x17, #0x1               // =1
               	csel	x0, xzr, x17, eq
               	ldp	x29, x30, [sp], #0x10
               	ret
