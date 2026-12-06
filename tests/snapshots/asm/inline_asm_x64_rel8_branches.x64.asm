
inline_asm_x64_rel8_branches.x64:	file format elf64-x86-64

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

<main>:
               	movl	$0x4, %eax
               	xorl	%ecx, %ecx
               	movq	%rax, %r10
               	movq	%rcx, %rax
               	movq	%r10, %rcx
               	addl	$0x3, %eax
               	loop	<addr>
               	cmpl	$0xc, %eax
               	je	<addr>
               	movl	$0x1, %eax
               	retq
               	movl	$0x1, %eax
               	xorl	%ecx, %ecx
               	jrcxz	<addr>
               	addl	$0xa, %eax
               	cmpl	$0x1, %eax
               	jne	<addr>
               	movl	$0x1, %eax
               	movl	$0x5, %ecx
               	jrcxz	<addr>
               	addl	$0xa, %eax
               	cmpl	$0xb, %eax
               	je	<addr>
               	movl	$0x2, %eax
               	retq
               	movl	$0x1, %eax
               	movabsq	$0x100000000, %rcx      # imm = 0x100000000
               	jecxz	<addr>
               	addl	$0xa, %eax
               	cmpl	$0x1, %eax
               	jne	<addr>
               	movl	$0x1, %eax
               	movabsq	$0x100000000, %rcx      # imm = 0x100000000
               	jrcxz	<addr>
               	addl	$0xa, %eax
               	cmpl	$0xb, %eax
               	je	<addr>
               	movl	$0x3, %eax
               	retq
               	movl	$0xa, %eax
               	xorl	%ecx, %ecx
               	movq	%rax, %r10
               	movq	%rcx, %rax
               	movq	%r10, %rcx
               	movl	$0x3, %edx
               	addl	$0x1, %eax
               	cmpl	%edx, %eax
               	loopne	<addr>
               	cmpl	$0x3, %eax
               	jne	<addr>
               	movl	$0x2, %eax
               	xorl	%ecx, %ecx
               	movq	%rax, %r10
               	movq	%rcx, %rax
               	movq	%r10, %rcx
               	movl	$0x1e, %edx
               	addl	$0x1, %eax
               	cmpl	%edx, %eax
               	loopne	<addr>
               	cmpl	$0x2, %eax
               	je	<addr>
               	movl	$0x4, %eax
               	retq
               	movl	$0x2a, %eax
               	retq
