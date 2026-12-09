
function_type_param.x64:	file format elf64-x86-64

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

<mixed>:
               	pushq	%r14
               	pushq	%rbp
               	pushq	%rbx
               	movq	%rdi, %rbx
               	movq	%rdx, %rbp
               	movq	%rbx, %rdi
               	callq	*%rsi
               	leal	(%rbx,%rax), %r14d
               	movq	%rbx, %rdi
               	callq	*%rbp
               	addl	%r14d, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	retq

<apply1>:
               	pushq	%rax
               	movq	%rdi, %rax
               	movq	%rsi, %rdi
               	popq	%r11
               	jmpq	*%rax

<inc>:
               	leal	0x1(%rdi), %eax
               	retq

<neg>:
               	movl	%edi, %eax
               	negl	%eax
               	retq

<main>:
               	xorl	%eax, %eax
               	retq
