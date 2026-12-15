
chacha20_block_on_a_local_array.x64:	file format elf64-x86-64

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

<chacha_block>:
               	subq	$0x88, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbp
               	pushq	%rbx
               	movq	%rdi, 0x38(%rsp)
               	leaq	0x70(%rsp), %rax
               	movups	(%rsi), %xmm14
               	movups	%xmm14, (%rax)
               	movups	0x10(%rsi), %xmm14
               	movups	%xmm14, 0x10(%rax)
               	movups	0x20(%rsi), %xmm14
               	movups	%xmm14, 0x20(%rax)
               	movups	0x30(%rsi), %xmm14
               	movups	%xmm14, 0x30(%rax)
               	xorl	%r12d, %r12d
               	movl	0x70(%rsp), %eax
               	movl	0x80(%rsp), %r14d
               	leal	(%rax,%r14), %ecx
               	movl	%ecx, %ebp
               	xorl	0xa0(%rsp), %ebp
               	rorl	$0x10, %ebp
               	movl	%ebp, %eax
               	addl	0x90(%rsp), %eax
               	xorl	%eax, %r14d
               	rorl	$0x14, %r14d
               	leal	(%rcx,%r14), %r10d
               	movq	%r10, 0x50(%rsp)
               	xorl	0x50(%rsp), %ebp
               	rorl	$0x18, %ebp
               	leal	(%rax,%rbp), %r10d
               	movq	%r10, 0x48(%rsp)
               	xorl	0x48(%rsp), %r14d
               	rorl	$0x19, %r14d
               	movl	0x74(%rsp), %ecx
               	addl	0x84(%rsp), %ecx
               	movl	%ecx, %ebx
               	xorl	0xa4(%rsp), %ebx
               	rorl	$0x10, %ebx
               	movl	%ebx, %eax
               	addl	0x94(%rsp), %eax
               	movl	%eax, %r9d
               	xorl	0x84(%rsp), %r9d
               	rorl	$0x14, %r9d
               	leal	(%rcx,%r9), %r10d
               	movq	%r10, 0x60(%rsp)
               	xorl	0x60(%rsp), %ebx
               	rorl	$0x18, %ebx
               	leal	(%rax,%rbx), %r10d
               	movq	%r10, 0x40(%rsp)
               	xorl	0x40(%rsp), %r9d
               	rorl	$0x19, %r9d
               	movl	0x78(%rsp), %ecx
               	addl	0x88(%rsp), %ecx
               	movl	%ecx, %edi
               	xorl	0xa8(%rsp), %edi
               	rorl	$0x10, %edi
               	movl	%edi, %eax
               	addl	0x98(%rsp), %eax
               	movl	%eax, %r8d
               	xorl	0x88(%rsp), %r8d
               	rorl	$0x14, %r8d
               	leal	(%rcx,%r8), %r10d
               	movq	%r10, 0x58(%rsp)
               	xorl	0x58(%rsp), %edi
               	rorl	$0x18, %edi
               	leal	(%rax,%rdi), %r13d
               	xorl	%r13d, %r8d
               	rorl	$0x19, %r8d
               	movl	0x7c(%rsp), %ecx
               	movl	%ecx, %edx
               	addl	0x8c(%rsp), %edx
               	movl	%edx, %eax
               	xorl	0xac(%rsp), %eax
               	rorl	$0x10, %eax
               	movl	%eax, %ecx
               	addl	0x9c(%rsp), %ecx
               	movl	%ecx, %esi
               	xorl	0x8c(%rsp), %esi
               	rorl	$0x14, %esi
               	leal	(%rdx,%rsi), %r10d
               	movq	%r10, 0x68(%rsp)
               	xorl	0x68(%rsp), %eax
               	rorl	$0x18, %eax
               	leal	(%rcx,%rax), %r15d
               	xorl	%r15d, %esi
               	rorl	$0x19, %esi
               	movq	0x50(%rsp), %rcx
               	addl	%r9d, %ecx
               	xorl	%ecx, %eax
               	rorl	$0x10, %eax
               	leal	(%r13,%rax), %r10d
               	xorl	%r10d, %r9d
               	rorl	$0x14, %r9d
               	addl	%r9d, %ecx
               	movl	%ecx, 0x70(%rsp)
               	xorl	%ecx, %eax
               	rorl	$0x18, %eax
               	movl	%eax, 0xac(%rsp)
               	addl	%r10d, %eax
               	movl	%eax, 0x98(%rsp)
               	xorl	%eax, %r9d
               	rorl	$0x19, %r9d
               	movl	%r9d, 0x84(%rsp)
               	movq	0x60(%rsp), %rax
               	addl	%r8d, %eax
               	xorl	%eax, %ebp
               	rorl	$0x10, %ebp
               	leal	(%r15,%rbp), %edx
               	xorl	%edx, %r8d
               	rorl	$0x14, %r8d
               	addl	%r8d, %eax
               	movl	%eax, 0x74(%rsp)
               	xorl	%eax, %ebp
               	rorl	$0x18, %ebp
               	movl	%ebp, 0xa0(%rsp)
               	leal	(%rdx,%rbp), %eax
               	movl	%eax, 0x9c(%rsp)
               	xorl	%eax, %r8d
               	rorl	$0x19, %r8d
               	movl	%r8d, 0x88(%rsp)
               	movq	0x58(%rsp), %rax
               	addl	%esi, %eax
               	xorl	%eax, %ebx
               	rorl	$0x10, %ebx
               	movq	0x48(%rsp), %rdx
               	addl	%ebx, %edx
               	xorl	%edx, %esi
               	rorl	$0x14, %esi
               	addl	%esi, %eax
               	movl	%eax, 0x78(%rsp)
               	xorl	%eax, %ebx
               	rorl	$0x18, %ebx
               	movl	%ebx, 0xa4(%rsp)
               	leal	(%rdx,%rbx), %eax
               	movl	%eax, 0x90(%rsp)
               	xorl	%eax, %esi
               	rorl	$0x19, %esi
               	movl	%esi, 0x8c(%rsp)
               	movq	0x68(%rsp), %rax
               	addl	%r14d, %eax
               	xorl	%eax, %edi
               	rorl	$0x10, %edi
               	movq	0x40(%rsp), %rdx
               	addl	%edi, %edx
               	xorl	%edx, %r14d
               	rorl	$0x14, %r14d
               	addl	%r14d, %eax
               	movl	%eax, 0x7c(%rsp)
               	xorl	%eax, %edi
               	rorl	$0x18, %edi
               	movl	%edi, 0xa8(%rsp)
               	leal	(%rdx,%rdi), %eax
               	movl	%eax, 0x94(%rsp)
               	xorl	%eax, %r14d
               	rorl	$0x19, %r14d
               	movl	%r14d, 0x80(%rsp)
               	incl	%r12d
               	cmpl	$0xa, %r12d
               	jl	<addr>
               	movl	0x70(%rsp), %eax
               	addl	$0x61707865, %eax       # imm = 0x61707865
               	movq	0x38(%rsp), %r10
               	movl	%eax, (%r10)
               	movl	0x74(%rsp), %eax
               	addl	$0x3320646e, %eax       # imm = 0x3320646E
               	movq	0x38(%rsp), %r10
               	movl	%eax, 0x4(%r10)
               	movl	0x78(%rsp), %eax
               	addl	$0x79622d32, %eax       # imm = 0x79622D32
               	movq	0x38(%rsp), %r10
               	movl	%eax, 0x8(%r10)
               	movl	0x7c(%rsp), %eax
               	addl	$0x6b206574, %eax       # imm = 0x6B206574
               	movq	0x38(%rsp), %r10
               	movl	%eax, 0xc(%r10)
               	movl	0x80(%rsp), %eax
               	addl	$0x3020100, %eax        # imm = 0x3020100
               	movq	0x38(%rsp), %r10
               	movl	%eax, 0x10(%r10)
               	movl	0x84(%rsp), %eax
               	addl	$0x7060504, %eax        # imm = 0x7060504
               	movq	0x38(%rsp), %r10
               	movl	%eax, 0x14(%r10)
               	movl	0x88(%rsp), %eax
               	addl	$0xb0a0908, %eax        # imm = 0xB0A0908
               	movq	0x38(%rsp), %r10
               	movl	%eax, 0x18(%r10)
               	movl	0x8c(%rsp), %eax
               	addl	$0xf0e0d0c, %eax        # imm = 0xF0E0D0C
               	movq	0x38(%rsp), %r10
               	movl	%eax, 0x1c(%r10)
               	movl	0x90(%rsp), %eax
               	addl	$0x13121110, %eax       # imm = 0x13121110
               	movq	0x38(%rsp), %r10
               	movl	%eax, 0x20(%r10)
               	movl	0x94(%rsp), %eax
               	addl	$0x17161514, %eax       # imm = 0x17161514
               	movq	0x38(%rsp), %r10
               	movl	%eax, 0x24(%r10)
               	movl	0x98(%rsp), %eax
               	addl	$0x1b1a1918, %eax       # imm = 0x1B1A1918
               	movq	0x38(%rsp), %r10
               	movl	%eax, 0x28(%r10)
               	movl	0x9c(%rsp), %eax
               	addl	$0x1f1e1d1c, %eax       # imm = 0x1F1E1D1C
               	movq	0x38(%rsp), %r10
               	movl	%eax, 0x2c(%r10)
               	movl	0xa0(%rsp), %eax
               	incl	%eax
               	movq	0x38(%rsp), %r10
               	movl	%eax, 0x30(%r10)
               	movl	0xa4(%rsp), %eax
               	addl	$0x9000000, %eax        # imm = 0x9000000
               	movq	0x38(%rsp), %r10
               	movl	%eax, 0x34(%r10)
               	movl	0xa8(%rsp), %eax
               	addl	$0x4a000000, %eax       # imm = 0x4A000000
               	movq	0x38(%rsp), %r10
               	movl	%eax, 0x38(%r10)
               	movl	0xac(%rsp), %eax
               	movq	0x38(%rsp), %r10
               	movl	%eax, 0x3c(%r10)
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x88, %rsp
               	retq

<main>:
               	subq	$0x48, %rsp
               	leaq	(%rsp), %rdi
               	leaq	<rip>, %rsi # <addr>
               	callq	<addr>
               	xorl	%eax, %eax
               	cmpl	$0xe4e7f110, (%rsp)     # imm = 0xE4E7F110
               	je	<addr>
               	incl	%eax
               	addq	$0x48, %rsp
               	retq
               	movl	$0x1, %eax
               	cmpl	$0x15593bd1, 0x4(%rsp)  # imm = 0x15593BD1
               	jne	<addr>
               	movl	$0x2, %eax
               	cmpl	$0x1fdd0f50, 0x8(%rsp)  # imm = 0x1FDD0F50
               	jne	<addr>
               	movl	$0x3, %eax
               	cmpl	$0xc47120a3, 0xc(%rsp)  # imm = 0xC47120A3
               	jne	<addr>
               	movl	$0x4, %eax
               	cmpl	$0xc7f4d1c7, 0x10(%rsp) # imm = 0xC7F4D1C7
               	jne	<addr>
               	movl	$0x5, %eax
               	cmpl	$0x368c033, 0x14(%rsp)  # imm = 0x368C033
               	jne	<addr>
               	movl	$0x6, %eax
               	cmpl	$0x9aaa2204, 0x18(%rsp) # imm = 0x9AAA2204
               	jne	<addr>
               	movl	$0x7, %eax
               	cmpl	$0x4e6cd4c3, 0x1c(%rsp) # imm = 0x4E6CD4C3
               	jne	<addr>
               	movl	$0x8, %eax
               	cmpl	$0x466482d2, 0x20(%rsp) # imm = 0x466482D2
               	jne	<addr>
               	movl	$0x9, %eax
               	cmpl	$0x9aa9f07, 0x24(%rsp)  # imm = 0x9AA9F07
               	jne	<addr>
               	movl	$0xa, %eax
               	cmpl	$0x5d7c214, 0x28(%rsp)  # imm = 0x5D7C214
               	jne	<addr>
               	movl	$0xb, %eax
               	cmpl	$0xa2028bd9, 0x2c(%rsp) # imm = 0xA2028BD9
               	jne	<addr>
               	movl	$0xc, %eax
               	cmpl	$0xd19c12b5, 0x30(%rsp) # imm = 0xD19C12B5
               	jne	<addr>
               	movl	$0xd, %eax
               	cmpl	$0xb94e16de, 0x34(%rsp) # imm = 0xB94E16DE
               	jne	<addr>
               	movl	$0xe, %eax
               	cmpl	$0xe883d0cb, 0x38(%rsp) # imm = 0xE883D0CB
               	jne	<addr>
               	movl	$0xf, %eax
               	cmpl	$0x4e3c50a2, 0x3c(%rsp) # imm = 0x4E3C50A2
               	jne	<addr>
               	xorl	%eax, %eax
               	addq	$0x48, %rsp
               	retq
