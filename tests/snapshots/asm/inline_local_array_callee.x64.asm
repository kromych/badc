
inline_local_array_callee.x64:	file format elf64-x86-64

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

<f1>:
               	movl	%edi, %eax
               	shll	%eax
               	movl	%edi, %ecx
               	subl	%eax, %ecx
               	imull	$0x64, %ecx, %eax
               	addl	%edi, %eax
               	retq

<f2>:
               	leal	0x1(%rdi), %eax
               	shll	%edi
               	leal	(%rax,%rdi), %ecx
               	imull	$0x64, %ecx, %ecx
               	addl	%ecx, %eax
               	retq

<f3>:
               	leal	0x1(%rdi), %eax
               	movl	%eax, %ecx
               	shll	%ecx
               	imull	$0x64, %ecx, %ecx
               	addl	%ecx, %eax
               	retq

<main>:
               	xorl	%edx, %edx
               	movq	$-0x4, %rax
               	movl	%eax, %ecx
               	shll	%ecx
               	movl	%eax, %esi
               	subl	%ecx, %esi
               	imull	$0xf4243, %edx, %edx    # imm = 0xF4243
               	imull	$0x7, %esi, %esi
               	addl	%eax, %esi
               	leal	(%rdx,%rsi), %edi
               	leal	0x1(%rax), %edx
               	leal	-0x1(%rax), %esi
               	movl	%edx, %r8d
               	subl	%esi, %r8d
               	imull	$0xf4243, %edi, %edi    # imm = 0xF4243
               	imull	$0x7, %r8d, %r8d
               	addl	%edx, %r8d
               	addl	%r8d, %edi
               	movl	%ecx, %r8d
               	subl	%eax, %r8d
               	imull	$0xf4243, %edi, %edi    # imm = 0xF4243
               	imull	$0x7, %r8d, %r8d
               	addl	%ecx, %r8d
               	addl	%r8d, %edi
               	movl	%esi, %r8d
               	subl	%edx, %r8d
               	imull	$0xf4243, %edi, %edi    # imm = 0xF4243
               	imull	$0x7, %r8d, %r8d
               	addl	%esi, %r8d
               	addl	%r8d, %edi
               	leal	(%rax,%rdx), %r8d
               	imull	$0xf4243, %edi, %edi    # imm = 0xF4243
               	imull	$0x7, %r8d, %r8d
               	addl	%eax, %r8d
               	addl	%r8d, %edi
               	leal	(%rdx,%rcx), %r8d
               	imull	$0xf4243, %edi, %edi    # imm = 0xF4243
               	imull	$0x7, %r8d, %r8d
               	addl	%r8d, %edx
               	addl	%edi, %edx
               	leal	(%rcx,%rsi), %edi
               	imull	$0xf4243, %edx, %edx    # imm = 0xF4243
               	imull	$0x7, %edi, %edi
               	addl	%ecx, %edi
               	addl	%edi, %edx
               	leal	(%rsi,%rax), %edi
               	imull	$0xf4243, %edx, %edx    # imm = 0xF4243
               	imull	$0x7, %edi, %edi
               	addl	%edi, %esi
               	addl	%esi, %edx
               	imull	$0xf4243, %edx, %edx    # imm = 0xF4243
               	imull	$0x7, %ecx, %esi
               	addl	%eax, %esi
               	addl	%esi, %edx
               	leal	0x1(%rax), %esi
               	movl	%esi, %edi
               	shll	%edi
               	imull	$0xf4243, %edx, %edx    # imm = 0xF4243
               	imull	$0x7, %edi, %edi
               	addl	%esi, %edi
               	addl	%edi, %edx
               	movl	%ecx, %edi
               	shll	%edi
               	imull	$0xf4243, %edx, %edx    # imm = 0xF4243
               	imull	$0x7, %edi, %edi
               	addl	%edi, %ecx
               	addl	%edx, %ecx
               	decl	%eax
               	movl	%eax, %edx
               	shll	%edx
               	imull	$0xf4243, %ecx, %ecx    # imm = 0xF4243
               	imull	$0x7, %edx, %edx
               	addl	%edx, %eax
               	leal	(%rcx,%rax), %edx
               	movq	%rsi, %rax
               	cmpl	$0x4, %eax
               	jle	<addr>
               	cmpl	$0x33f7f8d8, %edx       # imm = 0x33F7F8D8
               	je	<addr>
               	movl	$0x6, %eax
               	retq
               	xorl	%eax, %eax
               	retq
