
inline_asm_goto_output.x64:	file format elf64-x86-64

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

<classify>:
               	subq	$0x18, %rsp
               	movslq	%edi, %rdi
               	movq	%rdi, %rcx
               	movl	%ecx, %eax
               	addl	$0x1, %eax
               	cmpl	$0xa, %ecx
               	jg	<addr>
               	movl	%eax, 0x8(%rsp)
               	jmp	<addr>
               	movl	%eax, 0x8(%rsp)
               	jmp	<addr>
               	movl	0x8(%rsp), %eax
               	addq	$0x18, %rsp
               	retq
               	movl	0x8(%rsp), %eax
               	addl	$0x64, %eax
               	addq	$0x18, %rsp
               	retq

<accumulate>:
               	subq	$0x18, %rsp
               	movq	%rdi, (%rsp)
               	movl	%edi, (%rsp)
               	movl	(%rsp), %eax
               	addl	$0x5, %eax
               	jmp	<addr>
               	movl	%eax, (%rsp)
               	jmp	<addr>
               	movl	%eax, (%rsp)
               	jmp	<addr>
               	movq	$-0x1, %rax
               	addq	$0x18, %rsp
               	retq
               	movl	(%rsp), %eax
               	addq	$0x18, %rsp
               	retq

<main>:
               	subq	$0x18, %rsp
               	movl	$0x3, %ecx
               	movl	%ecx, %eax
               	addl	$0x1, %eax
               	cmpl	$0xa, %ecx
               	jg	<addr>
               	movl	%eax, 0x8(%rsp)
               	jmp	<addr>
               	movl	%eax, 0x8(%rsp)
               	jmp	<addr>
               	movl	0x8(%rsp), %eax
               	cmpl	$0x4, %eax
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x18, %rsp
               	retq
               	movl	$0x14, %ecx
               	movl	%ecx, %eax
               	addl	$0x1, %eax
               	cmpl	$0xa, %ecx
               	jg	<addr>
               	movl	%eax, 0x8(%rsp)
               	jmp	<addr>
               	movl	%eax, 0x8(%rsp)
               	jmp	<addr>
               	movl	0x8(%rsp), %eax
               	cmpl	$0x79, %eax
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x18, %rsp
               	retq
               	movl	$0x25, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	addl	$0x5, %eax
               	jmp	<addr>
               	movl	%eax, 0x8(%rsp)
               	jmp	<addr>
               	movl	%eax, 0x8(%rsp)
               	jmp	<addr>
               	movl	$0x3, %eax
               	addq	$0x18, %rsp
               	retq
               	movl	0x8(%rsp), %eax
               	cmpl	$0x2a, %eax
               	jne	<addr>
               	movl	$0x2a, %eax
               	addq	$0x18, %rsp
               	retq
               	movl	0x8(%rsp), %eax
               	addl	$0x64, %eax
               	jmp	<addr>
               	movl	0x8(%rsp), %eax
               	addl	$0x64, %eax
               	jmp	<addr>
