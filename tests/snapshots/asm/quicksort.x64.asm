
quicksort.x64:	file format elf64-x86-64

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

<swap>:
               	movl	(%rdi), %eax
               	movl	(%rsi), %ecx
               	movl	%ecx, (%rdi)
               	movl	%eax, (%rsi)
               	retq

<partition>:
               	movslq	%esi, %rsi
               	movslq	%edx, %rdx
               	movl	(%rdi,%rdx,4), %r8d
               	leaq	-0x1(%rsi), %rax
               	jmp	<addr>
               	incq	%rsi
               	cmpl	%edx, %esi
               	jge	<addr>
               	movl	(%rdi,%rsi,4), %ecx
               	nopw	(%rax,%rax)
               	cmpl	%r8d, %ecx
               	jg	<addr>
               	leaq	0x1(%rax), %r9
               	movl	0x4(%rdi,%rax,4), %r10d
               	movl	%ecx, 0x4(%rdi,%rax,4)
               	movl	%r10d, (%rdi,%rsi,4)
               	movq	%r9, %rax
               	jmp	<addr>
               	incl	%eax
               	movslq	%eax, %rcx
               	movl	(%rdi,%rcx,4), %esi
               	movl	(%rdi,%rdx,4), %r8d
               	movl	%r8d, (%rdi,%rcx,4)
               	movl	%esi, (%rdi,%rdx,4)
               	retq

<quicksort>:
               	subq	$0x20, %rsp
               	pushq	%rbx
               	movslq	%esi, %rcx
               	movslq	%edx, %rdx
               	cmpl	%edx, %ecx
               	jge	<addr>
               	movl	(%rdi,%rdx,4), %r9d
               	leaq	-0x1(%rcx), %rax
               	movq	%rcx, %rsi
               	nop
               	jmp	<addr>
               	incq	%rsi
               	cmpl	%edx, %esi
               	jge	<addr>
               	movl	(%rdi,%rsi,4), %r8d
               	cmpl	%r9d, %r8d
               	jg	<addr>
               	leaq	0x1(%rax), %r10
               	movl	0x4(%rdi,%rax,4), %r11d
               	movl	%r8d, 0x4(%rdi,%rax,4)
               	movl	%r11d, (%rdi,%rsi,4)
               	movq	%r10, %rax
               	jmp	<addr>
               	leal	0x1(%rax), %ebx
               	movslq	%ebx, %rax
               	movl	(%rdi,%rax,4), %esi
               	movl	(%rdi,%rdx,4), %r8d
               	movl	%r8d, (%rdi,%rax,4)
               	movl	%esi, (%rdi,%rdx,4)
               	leal	-0x1(%rbx), %eax
               	movq	%rdi, 0x18(%rsp)
               	movq	%rdx, 0x10(%rsp)
               	movq	%rcx, %rsi
               	movq	%rax, %rdx
               	callq	<addr>
               	movq	0x18(%rsp), %rdi
               	movq	0x10(%rsp), %rdx
               	leal	0x1(%rbx), %esi
               	callq	<addr>
               	popq	%rbx
               	addq	$0x20, %rsp
               	retq

<main>:
               	pushq	%rbx
               	movl	$0x14, %edi
               	callq	<addr>
               	movq	%rax, %rbx
               	movabsq	$0x70000000c, %rax      # imm = 0x70000000C
               	movq	%rax, (%rbx)
               	movabsq	$0x50000000f, %rax      # imm = 0x50000000F
               	movq	%rax, 0x8(%rbx)
               	movl	$0xa, 0x10(%rbx)
               	movq	%rbx, %rdi
               	xorl	%esi, %esi
               	movl	$0x4, %edx
               	callq	<addr>
               	movl	(%rbx), %eax
               	cmpl	$0x5, %eax
               	je	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	retq
               	movl	0x4(%rbx), %eax
               	cmpl	$0x7, %eax
               	je	<addr>
               	movl	$0x2, %eax
               	popq	%rbx
               	retq
               	movl	0x8(%rbx), %eax
               	cmpl	$0xa, %eax
               	je	<addr>
               	movl	$0x3, %eax
               	popq	%rbx
               	retq
               	movl	0xc(%rbx), %eax
               	cmpl	$0xc, %eax
               	je	<addr>
               	movl	$0x4, %eax
               	popq	%rbx
               	retq
               	movl	0x10(%rbx), %eax
               	cmpl	$0xf, %eax
               	je	<addr>
               	movl	$0x5, %eax
               	popq	%rbx
               	retq
               	xorl	%eax, %eax
               	popq	%rbx
               	retq
