
copy_out_of_an_object_in_a_reused_frame_cell.x64:	file format elf64-x86-64

Disassembly of section .text:

<_start>:
               	xorl	%ebp, %ebp
               	movq	%rsp, %rdi
               	movl	$<entry_off>, %esi
               	callq	<addr>
               	ud2
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3

<copy_second>:
               	movabsq	$0x6605086600000000, %rax # imm = 0x6605086600000000
               	movq	%rax, <rip> # <addr>
               	retq

<main>:
               	pushq	%rax
               	callq	<addr>
               	cmpl	$0x0, <rip> # <addr>
               	movl	$0x1, %eax
               	jne	<addr>
               	cmpl	$0x66050866, <rip> # imm = 0x66050866
                                                # <addr>
               	setne	%al
               	movzbq	%al, %rax
               	popq	%r11
               	retq
