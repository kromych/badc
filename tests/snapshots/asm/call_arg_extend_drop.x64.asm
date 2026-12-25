
call_arg_extend_drop.x64:	file format elf64-x86-64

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

<fib>:
               	cmpl	$0x2, %edi
               	jl	<addr>
               	pushq	%rax
               	pushq	%r15
               	pushq	%r14
               	pushq	%rbp
               	pushq	%rbx
               	movq	%rdi, %r14
               	xorl	%r15d, %r15d
               	leal	-0x1(%r14), %ebx
               	xorl	%ebp, %ebp
               	cmpl	$0x2, %ebx
               	jl	<addr>
               	leal	-0x1(%rbx), %edi
               	callq	<addr>
               	subl	$0x2, %ebx
               	addl	%eax, %ebp
               	cmpl	$0x2, %ebx
               	jge	<addr>
               	leal	(%rbp,%rbx), %eax
               	subl	$0x2, %r14d
               	addl	%eax, %r15d
               	cmpl	$0x2, %r14d
               	jge	<addr>
               	leal	(%r15,%r14), %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	popq	%r15
               	popq	%r11
               	retq
               	movq	%rdi, %rax
               	retq

<main>:
               	subq	$0x28, %rsp
               	movabsq	$0x7fffffff00000005, %rax # imm = 0x7FFFFFFF00000005
               	movq	%rax, 0x18(%rsp)
               	movq	0x18(%rsp), %rcx
               	leal	-0x1(%rcx), %eax
               	leal	0x1(%rcx), %edx
               	addl	%edx, %eax
               	cmpl	$0xa, %eax
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x28, %rsp
               	retq
               	leal	0xf(%rcx), %edi
               	movq	%rcx, 0x8(%rsp)
               	callq	<addr>
               	movq	0x8(%rsp), %rcx
               	cmpl	$0x1a6d, %eax           # imm = 0x1A6D
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x28, %rsp
               	retq
               	leal	-0xc(%rcx), %eax
               	movslq	%eax, %rax
               	leaq	(%rax,%rax,2), %rax
               	cmpq	$-0x15, %rax
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x28, %rsp
               	retq
               	leal	0xeb(%rcx), %eax
               	movsbq	%al, %rax
               	subl	$0xff0, %ecx            # imm = 0xFF0
               	movswq	%cx, %rcx
               	imull	$0x64, %eax, %eax
               	addl	%ecx, %eax
               	cmpl	$0xffffe9d5, %eax       # imm = 0xFFFFE9D5
               	je	<addr>
               	movl	$0x4, %eax
               	addq	$0x28, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x28, %rsp
               	retq
