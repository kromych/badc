
rotate_count_read_by_a_return.x64:	file format elf64-x86-64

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

<rotate_left>:
               	movl	$0x20, %eax
               	subq	%rsi, %rax
               	movq	%rdi, %rdx
               	movq	%rax, %rcx
               	rorl	%cl, %edx
               	movl	%edx, <rip> # <addr>
               	retq

<main>:
               	pushq	%rax
               	pushq	%rbp
               	pushq	%rbx
               	movl	$0x1, %ebx
               	movl	$0x12345678, %edi       # imm = 0x12345678
               	movq	%rbx, %rcx
               	negq	%rcx
               	movq	%rdi, %rbp
               	rorl	%cl, %ebp
               	movq	%rbx, %rsi
               	nopl	(%rax,%rax)
               	callq	<addr>
               	movl	$0x20, %ecx
               	subq	%rbx, %rcx
               	cmpq	%rcx, %rax
               	jne	<addr>
               	cmpl	%ebp, <rip> # <addr>
               	jne	<addr>
               	incq	%rbx
               	nopl	(%rax)
               	cmpl	$0x20, %ebx
               	jb	<addr>
               	xorl	%eax, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r11
               	retq
               	movl	$0x2, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r11
               	retq
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r11
               	retq
